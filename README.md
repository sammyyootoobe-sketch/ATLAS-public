# ATLAS: Autonomous Technology & Learning System

ATLAS is a local-first AI organisation for Windows. It runs AI models on your own PC, with no cloud required, and puts them into "offices" that each handle one area of work. One person, the Owner, has final say over everything.

**Status:** work in progress.

## What it can do now

- **Chat** with a local model, plus web search through a self-hosted SearXNG (read-only, with sources).
- **Council:** several models vote on decisions; anything unclear goes to the Owner.
- **Lessons:** lessons, practicals, practice questions and a revision planner for GCSE subjects, using past papers indexed on your PC.
- **Pictures and short videos** through a local ComfyUI.
- **Text animations**, a 3D Scene Builder (.glb), projects, and backups to a second drive.
- **Safety rules:** deleting, sending, signing in and buying always ask the Owner first.

## Built with

- Tauri 2
- React + TypeScript (Vite)
- Rust, in the `atlas-core` and `atlas-voice` crates
- llama.cpp servers for the models

## Running it

You need Node 20+, Rust (stable) and the Tauri 2 prerequisites for Windows.

```
npm install
npm run tauri dev
```

The models aren't included. ATLAS expects local OpenAI-compatible servers on `127.0.0.1` (chat on port 8080, embeddings on 8081) and keeps its data in `D:\ATLAS` on Windows. You can change that with `ATLAS_DATA_ROOT`.

## Licence

MIT. See [LICENSE](LICENSE).
