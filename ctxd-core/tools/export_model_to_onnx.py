#!/usr/bin/env python3
"""
Export sentence-transformers model to ONNX format for use in Rust.

This script converts the all-MiniLM-L6-v2 model to ONNX format, which can then
be loaded by the Rust ONNX Runtime for high-performance inference.

Usage:
    python export_model_to_onnx.py [--model MODEL_NAME] [--output OUTPUT_PATH]
"""

import argparse
import logging
from pathlib import Path

logging.basicConfig(level=logging.INFO)
logger = logging.getLogger(__name__)


def export_to_onnx(model_name: str, output_path: Path):
    """
    Export a sentence-transformers model to ONNX format.

    Args:
        model_name: Name of the sentence-transformers model
        output_path: Path where the ONNX model will be saved
    """
    try:
        from sentence_transformers import SentenceTransformer
        import torch
        from transformers.onnx import export as onnx_export
        from transformers import AutoTokenizer, AutoModel
    except ImportError as e:
        logger.error(
            f"Required packages not installed: {e}\n"
            "Please install: pip install sentence-transformers transformers[onnx] torch"
        )
        raise

    # Create output directory
    output_path = Path(output_path)
    output_path.parent.mkdir(parents=True, exist_ok=True)

    logger.info(f"Loading model: {model_name}")

    # Load the sentence-transformers model to verify it works
    st_model = SentenceTransformer(model_name)
    logger.info(f"Model loaded successfully. Embedding dimension: {st_model.get_sentence_embedding_dimension()}")

    # Get the underlying transformer model
    # sentence-transformers wraps a HuggingFace model
    logger.info("Extracting underlying transformer model...")

    # Load the base transformer model and tokenizer
    tokenizer = AutoTokenizer.from_pretrained(model_name)
    model = AutoModel.from_pretrained(model_name)

    # Set model to evaluation mode (disables dropout, etc.)
    model.eval()  # This is PyTorch's eval() method, not Python's eval() builtin

    logger.info(f"Exporting to ONNX format: {output_path}")

    # Create dummy input for tracing
    dummy_input = tokenizer(
        "This is a sample sentence.",
        return_tensors="pt",
        padding=True,
        truncation=True,
        max_length=512
    )

    # Export to ONNX
    with torch.no_grad():
        torch.onnx.export(
            model,
            (dummy_input['input_ids'], dummy_input['attention_mask']),
            str(output_path),
            input_names=['input_ids', 'attention_mask'],
            output_names=['last_hidden_state'],
            dynamic_axes={
                'input_ids': {0: 'batch_size', 1: 'sequence_length'},
                'attention_mask': {0: 'batch_size', 1: 'sequence_length'},
                'last_hidden_state': {0: 'batch_size', 1: 'sequence_length'}
            },
            opset_version=14,
            do_constant_folding=True,
        )

    logger.info(f"✓ Model exported successfully to: {output_path}")
    logger.info(f"✓ Embedding dimension: {st_model.get_sentence_embedding_dimension()}")
    logger.info(f"✓ Model size: {output_path.stat().st_size / 1024 / 1024:.2f} MB")

    # Save tokenizer config as well
    tokenizer_path = output_path.parent / "tokenizer"
    tokenizer.save_pretrained(str(tokenizer_path))
    logger.info(f"✓ Tokenizer saved to: {tokenizer_path}")

    return output_path


def main():
    parser = argparse.ArgumentParser(
        description="Export sentence-transformers model to ONNX format"
    )
    parser.add_argument(
        "--model",
        type=str,
        default="all-MiniLM-L6-v2",
        help="Name of the sentence-transformers model to export (default: all-MiniLM-L6-v2)",
    )
    parser.add_argument(
        "--output",
        type=str,
        default="models/all-MiniLM-L6-v2.onnx",
        help="Output path for the ONNX model (default: models/all-MiniLM-L6-v2.onnx)",
    )

    args = parser.parse_args()

    try:
        export_to_onnx(args.model, Path(args.output))
        logger.info("\n✓ Export completed successfully!")
        logger.info("\nNext steps:")
        logger.info("1. The ONNX model is ready for use in Rust")
        logger.info("2. Update embeddings.rs to load this model")
        logger.info("3. Implement tokenization in Rust using the tokenizers crate")
    except Exception as e:
        logger.error(f"Export failed: {e}")
        import traceback
        traceback.print_exc()
        exit(1)


if __name__ == "__main__":
    main()
