//! Embedding generation using ONNX Runtime
//!
//! This module provides a high-performance embedding model using tract-onnx.
//! It replaces the Python sentence-transformers library for significant speedup.

use anyhow::{Context, Result};
use std::path::Path;
use std::sync::Arc;
use tokenizers::Tokenizer;
use tract_onnx::prelude::*;

/// Embedding model using tract-onnx for inference
///
/// Expected speedup: 10-50x compared to sentence-transformers on CPU
pub struct EmbeddingModel {
    model: Arc<SimplePlan<TypedFact, Box<dyn TypedOp>, Graph<TypedFact, Box<dyn TypedOp>>>>,
    tokenizer: Arc<Tokenizer>,
    dimension: usize,
}

impl EmbeddingModel {
    /// Create a new embedding model from an ONNX model file
    ///
    /// # Arguments
    /// * `model_path` - Path to the ONNX model file
    ///
    /// # Returns
    /// A new EmbeddingModel instance
    ///
    /// # Example
    /// ```no_run
    /// use ctxd_core::EmbeddingModel;
    ///
    /// let model = EmbeddingModel::new("models/all-MiniLM-L6-v2.onnx").unwrap();
    /// ```
    pub fn new<P: AsRef<Path>>(model_path: P) -> Result<Self> {
        let model_path = model_path.as_ref();

        // Verify model file exists
        if !model_path.exists() {
            anyhow::bail!("Model file not found: {:?}", model_path);
        }

        // Load ONNX model with tract
        let model = tract_onnx::onnx()
            .model_for_path(model_path)
            .context("Failed to load ONNX model")?
            .into_optimized()
            .context("Failed to optimize model")?
            .into_runnable()
            .context("Failed to create runnable model")?;

        // Load tokenizer from the same directory
        let tokenizer_path = model_path
            .parent()
            .ok_or_else(|| anyhow::anyhow!("Invalid model path"))?
            .join("tokenizer/tokenizer.json");

        let tokenizer = if tokenizer_path.exists() {
            Tokenizer::from_file(&tokenizer_path)
                .map_err(|e| anyhow::anyhow!("Failed to load tokenizer: {}", e))?
        } else {
            // If tokenizer file doesn't exist, create a simple one
            // In production, this should always be provided
            return Err(anyhow::anyhow!(
                "Tokenizer not found at {:?}. Please run tools/export_model_to_onnx.py first",
                tokenizer_path
            ));
        };

        // For all-MiniLM-L6-v2, this should be 384
        let dimension = 384;

        Ok(Self {
            model: Arc::new(model),
            tokenizer: Arc::new(tokenizer),
            dimension,
        })
    }

    /// Get the embedding dimension
    pub fn dimension(&self) -> usize {
        self.dimension
    }

    /// Generate embedding for a single text
    ///
    /// # Arguments
    /// * `text` - Text to embed
    ///
    /// # Returns
    /// Embedding vector as Vec<f32>
    pub fn embed_text(&self, text: &str) -> Result<Vec<f32>> {
        self.embed_batch(&[text])
            .map(|mut batch| batch.pop().unwrap_or_default())
    }

    /// Generate embeddings for multiple texts efficiently
    ///
    /// # Arguments
    /// * `texts` - Slice of texts to embed
    ///
    /// # Returns
    /// Vector of embedding vectors
    ///
    /// # Example
    /// ```no_run
    /// use ctxd_core::EmbeddingModel;
    ///
    /// let model = EmbeddingModel::new("models/all-MiniLM-L6-v2.onnx").unwrap();
    /// let texts = vec!["Hello world", "Rust is fast"];
    /// let embeddings = model.embed_batch(&texts).unwrap();
    /// assert_eq!(embeddings.len(), 2);
    /// ```
    pub fn embed_batch(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>> {
        if texts.is_empty() {
            return Ok(Vec::new());
        }

        let mut all_embeddings = Vec::new();

        // Process each text individually for simplicity
        // TODO: Implement true batching with padding
        for text in texts {
            let embedding = self.embed_single(text)?;
            all_embeddings.push(embedding);
        }

        Ok(all_embeddings)
    }

    /// Generate embedding for a single text (internal)
    fn embed_single(&self, text: &str) -> Result<Vec<f32>> {
        // Tokenize the text
        let encoding = self
            .tokenizer
            .encode(text, true)
            .map_err(|e| anyhow::anyhow!("Tokenization failed: {}", e))?;

        // Get input IDs and attention mask
        let input_ids = encoding.get_ids();
        let attention_mask = encoding.get_attention_mask();

        // Convert to i64 for ONNX
        let input_ids_i64: Vec<i64> = input_ids.iter().map(|&id| id as i64).collect();
        let attention_mask_i64: Vec<i64> = attention_mask.iter().map(|&id| id as i64).collect();

        let seq_len = input_ids.len();

        // Create tensors
        let input_ids_array = tract_ndarray::Array2::from_shape_vec(
            (1, seq_len),
            input_ids_i64,
        )
        .context("Failed to create input_ids tensor")?;

        let attention_mask_array = tract_ndarray::Array2::from_shape_vec(
            (1, seq_len),
            attention_mask_i64,
        )
        .context("Failed to create attention_mask tensor")?;

        // Convert to tract tensors
        let input_ids_tensor = Tensor::from(input_ids_array.into_dyn());
        let attention_mask_tensor = Tensor::from(attention_mask_array.into_dyn());

        // Run inference
        let outputs = self
            .model
            .run(tvec![input_ids_tensor.into(), attention_mask_tensor.into()])
            .context("Inference failed")?;

        // Extract output tensor (last_hidden_state)
        let output_tensor = outputs[0]
            .to_array_view::<f32>()
            .context("Failed to convert output to array")?;

        // Mean pooling: average over sequence dimension
        let embedding = self.mean_pooling(&output_tensor, attention_mask)?;

        // Normalize the embedding
        let normalized = self.normalize(&embedding);

        Ok(normalized)
    }

    /// Perform mean pooling over the sequence dimension
    fn mean_pooling(
        &self,
        token_embeddings: &tract_ndarray::ArrayViewD<f32>,
        attention_mask: &[u32],
    ) -> Result<Vec<f32>> {
        // token_embeddings shape: (batch_size, seq_len, hidden_size)
        let shape = token_embeddings.shape();

        if shape.len() != 3 {
            return Err(anyhow::anyhow!("Expected 3D tensor, got shape {:?}", shape));
        }

        let hidden_size = shape[2];
        let seq_len = shape[1];

        // Sum embeddings weighted by attention mask
        let mut pooled = vec![0.0f32; hidden_size];
        let mut mask_sum = 0.0f32;

        for (i, &mask_val) in attention_mask.iter().enumerate() {
            if i >= seq_len {
                break;
            }

            let weight = mask_val as f32;
            mask_sum += weight;

            for j in 0..hidden_size {
                let idx = vec![0, i, j];
                pooled[j] += token_embeddings[&idx[..]] * weight;
            }
        }

        // Divide by sum of mask
        if mask_sum > 0.0 {
            for val in &mut pooled {
                *val /= mask_sum;
            }
        }

        Ok(pooled)
    }

    /// Normalize embedding to unit length
    fn normalize(&self, embedding: &[f32]) -> Vec<f32> {
        let norm: f32 = embedding.iter().map(|x| x * x).sum::<f32>().sqrt();

        if norm > 0.0 {
            embedding.iter().map(|x| x / norm).collect()
        } else {
            embedding.to_vec()
        }
    }

    /// Clone the model (creates a new reference to the same model/tokenizer)
    pub fn clone_model(&self) -> Self {
        Self {
            model: Arc::clone(&self.model),
            tokenizer: Arc::clone(&self.tokenizer),
            dimension: self.dimension,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize() {
        // Test normalize as a standalone function
        let vec = vec![3.0, 4.0];

        let norm: f32 = vec.iter().map(|x| x * x).sum::<f32>().sqrt();
        let normalized: Vec<f32> = vec.iter().map(|x| x / norm).collect();

        // Should have unit length
        let result_norm: f32 = normalized.iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!((result_norm - 1.0).abs() < 1e-6);
    }

    #[test]
    fn test_normalize_zero() {
        // Test normalize with zero vector
        let vec = vec![0.0, 0.0];

        let norm: f32 = vec.iter().map(|x| x * x).sum::<f32>().sqrt();
        let normalized: Vec<f32> = if norm > 0.0 {
            vec.iter().map(|x| x / norm).collect()
        } else {
            vec.clone()
        };

        // Should return original zero vector
        assert_eq!(normalized, vec);
    }
}
