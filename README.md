# Qshrift SDK — Anti-AI & Anti-Screenshot GPU Rendering Engine

**Qshrift** protects sensitive data (API keys, database credentials, seed phrases, and proprietary code) from screen-reading AI agents, autonomous malware (such as token-stealing worms), and automated OCR/VLM capture.

## How It Works
- **Zero-Plaintext Client:** The Thin Client contains zero cryptographic secrets. Encrypted 16x24 glyph matrices and 16-shard temporal masks are generated dynamically on the Qshrift Cloud Engine.
- **16-Shard Temporal-Spatial Splitting:** Pixels are distributed across 16 chaotic shards per frame, defeating both static screenshots and multi-frame video blending.
- **Hardware-Accelerated WGPU:** Renders directly into GPU memory (VRAM) bypassing standard OS Accessibility trees and DOM scrapers.

## Quick Start

1. Download the latest binary for Linux, Windows, or macOS from the **Releases** page.
2. Run the client with your API key:

```bash
QSHRIFT_SERVER="https://qshrift.io" QSHRIFT_KEY="qsh_live_your_api_key" ./qshrift-client
```

## Pricing & API Access
To obtain a production API key (`qsh_live_...`) or enterprise license, contact the Qshrift team.
