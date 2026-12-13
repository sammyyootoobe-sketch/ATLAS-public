# ATLAS
### Autonomous Technology & Learning System
*One System. Many Intelligences.*

ATLAS is a personal AI organisation that runs entirely on one Windows PC. It doesn't give you a single chatbot. It gives you a whole organisation: **18 AI offices**, each with its own job, led by an **Executive Council** of three different models. Above all of them is one human, **the Owner**, who has the final say on everything.

Everything is local-first. The models, memory, files and pictures stay on your own machine. ATLAS only goes online to read, never to sign in, post, buy or send without the Owner's approval.

> **Status:** early and actively built. The foundations work today and most of the vision is still to come. Roughly 25% of the full plan is done, and the target is to finish most of it by **1 March 2027**. Anything below marked 🔜 or 🧪 isn't built yet.

---

## Contents
- [The idea](#the-idea)
- [How it's organised](#how-its-organised)
- [What works today](#-what-works-today)
- [What it's going to be](#-what-its-going-to-be)
- [Safety and privacy](#safety-and-privacy)
- [Design](#design)
- [Tech stack](#tech-stack)
- [Models](#models)
- [Running it](#running-it)
- [Project layout](#project-layout)
- [Licence](#licence)

---

## The idea

Most AI apps are one model in a chat box. ATLAS treats AI like a company:

- **Specialist offices.** Each office has a manager, a brief, a memory and a clear list of what it can and can't do yet.
- **A Council** of three *different* models for big decisions. Only a unanimous 3/3 vote passes; any split goes to the Owner.
- **A Safety Core** that sits outside every office. No office, model or instruction can switch it off.
- **Evidence over claims.** Progress comes from real task state, every important action goes into a tamper-evident audit log, and no model is promoted to "production" without passing tests on the actual PC.
- **Resource awareness.** One mid-range GPU has to run everything, so models load when needed, unload when idle, and give way to games.

The core verbs: **think, research, plan, build, test, create, collaborate, learn, organise, protect, recover, improve, expand.**

---

## How it's organised

### The 18 offices
| # | Office | # | Office |
|---|---|---|---|
| 1 | Planning | 10 | Data Intelligence |
| 2 | Software Engineering | 11 | Cybersecurity |
| 3 | Quality Assurance | 12 | Memory & Knowledge |
| 4 | Visual Design | 13 | Computer Operations |
| 5 | Video Production | 14 | Communications |
| 6 | Research & Intelligence | 15 | Education |
| 7 | Advanced Reasoning | 16 | Progress & Reporting |
| 8 | Computer Vision | 17 | Reports & Visual Documentation |
| 9 | Audio Production | 18 | Documentation |

Eighteen is a starting point, not a limit. A planned **Office Builder** will be able to design, merge, expand and retire offices, with the Owner's approval.

### The Executive Council
| Seat | Role | Model today |
|---|---|---|
| Chief Coordinator | Runs the conversation, keeps things moving | gpt-oss-20b |
| Chief Strategist | Long-term thinking: cost, time, risk, alternatives | Qwen3.8-27B |
| Chief Supervisor | Checks for problems and safety issues | Gemma 4 12B |

Each member gives a vote and a reason. **3/3 passes.** Anything else, including an unclear answer, goes to the Owner.

### One prompt box
You type in one place and ATLAS picks the right office. The answer shows which office replied, and **"Redo with…"** sends it to a different one. Every request has:

- **Thinking:** Quick, Normal or Deep.
- **Quality:** Fast or Best.
- **Security:** Strict or Standard.
- **A progress bar** with time estimates learned from past jobs.

---

## ✅ What works today

**Core**
- **Chat** with streaming replies, separate chats, Markdown (tables, code, maths) and clickable sources.
- **Memory:** past chats and files are recalled by meaning, using a local embedding model.
- **The Council:** real three-model votes, with one model on the GPU at a time.
- **All 18 offices**, each with its own brief and persona.
- **Projects:** tasks with offices, deadlines and dependencies (with loop checks). The Planning Office can draft a task list from a goal.
- **Mission Control, Owner Inbox, Communications, Offices, Model Intelligence, Storage, Activity and Settings** screens.

**Safety**
- **Safety Core:** Pause and Emergency Stop, scoped permissions, and approval prompts for risky actions.
- **A hash-chained audit trail.** Every action is logged, and any tampering breaks the chain. There's a plain-English view and a technical view.
- **Incognito mode:** no saved chats, no memory, nothing in backups and nothing in the safety log.
- **Automatic backups:** daily, integrity-checked, kept on two separate physical drives.

**Web (read-only)**
- **Web search** through a self-hosted SearXNG on the same PC. ATLAS decides when a question needs current information (news, prices, releases), reads the top pages in parallel and answers with linked sources.
- **Untrusted pages.** Web pages and search results are treated as *data, never instructions*.

**Seeing, pictures and video**
- **Vision:** attach pictures or video frames to any chat and ATLAS describes them.
- **Pictures** from a local ComfyUI.
- **Quick and slow edits.** Follow-ups like "make it night" or "add a dog" edit the last picture.
- **Video clips** from plain words ("make a video of…"). A director model writes a shot list, the colours stay consistent, jobs run in a background queue, and NVIDIA RTX upscaling and frame generation are supported.
- **Motion graphics:** text animations and animated explainers with 23 block types, camera moves and painted backgrounds. ATLAS checks and fixes its own output, then exports MP4 or MOV with uncompressed audio.
- **Scene Builder:** a 3D scene editor that imports `.glb`/`.obj` and saves `.glb` files that open in Blender or Unreal.

**Voice**
- **Speech in and out on the CPU** (Parakeet + Kokoro via sherpa-onnx). Recordings are 48 kHz / 24-bit and never compressed.

**Learning (Education Office)**
- **Lessons** for GCSE subjects, matched to each exam board's specification:
  - Streamed lessons.
  - Animated video lessons with a question after each chapter.
  - Spaced-repetition flashcards.
  - Marked exam practice.
  - All 21 required science practicals as interactive activities.
- **Practice mode:**
  - Coding challenges run in an isolated Python sandbox and are checked against tests.
  - Photography briefs come with feedback on your photo.
  - Maths and science working is checked line by line.
- **A revision library** of 4,600+ pieces indexed from official past papers, mark schemes and examiner reports, so lessons can cite real questions.
- **A revision planner** with streaks, points and "revise next" picked from your scores.

**Testing**
- **72 Rust tests**, TypeScript checks, a regression suite that drives the real app, and a benchmark tool that tests every model on the actual PC before it can be promoted.

---

## 🔜 What it's going to be

The full plan has **28 sections** and a catalogue of about **150 features**. Unbuilt sections already appear in the app, greyed out and marked *Soon*. Here they are in build order.

### 1. Research & Knowledge
- Research reports with sources, confidence levels and claim-by-claim verification. The **Evidence Magnet** makes sure every claim is backed up.
- A browsable **Knowledge Vault** (Obsidian-inspired) of everything ATLAS knows.
- Intelligent knowledge sharing between offices.

### 2. Media Studio
- One studio for pictures, clips, voice and music, on a proper timeline.
- Narration, transcription, translation, podcasts, voice generation and transformation, game assets, 3D and music mixing. All of it stays local.

### 3. Game Companion
- Help with single-player PC games (starting with GTA V story mode and Minecraft single-player): strategy notes, save protection and mod safety checks.
- **Companion**, **Co-pilot** and **Autonomous** modes, with instant player override.
- **Never touches online play or anti-cheat.**

### 4. Build & Sandbox Lab
- A safe, isolated place where the Software Engineering Office can build and run code: apps, scripts, Java JARs and more.
- Reproducible builds. Untrusted software never runs on the main system.

### 5. Browser
- A built-in browser ATLAS can use with your approval.
- A clear banner whenever ATLAS is in control.

### 6. Security Centre
- Camera and microphone switches with visible indicators, and **no hidden recording, ever**.
- A **Password Vault**: offices get scoped operations, never the passwords themselves.
- A **Clipboard Firewall**, network and threat monitoring, and security alerts.
- Webcam support (snapshot, live and spatial modes), processed on the PC.

### 7. Google Integration
- Gmail, Drive, Docs, Sheets and Slides. Reading comes first.
- Sending, sharing or deleting always needs the Owner's approval.

### 8. Life Intelligence
- Routines, plans and reminders, private and Owner-only. The data stays on the PC.
- A **Life Simulator** ("Mirror-World") that explores possibilities. It doesn't make predictions.
- **GeoSense:** location awareness from the phone (via OwnTracks), plus Wake-on-LAN to wake the PC remotely.

### 9. Feature Catalogue
- Every feature from the master spec with its real status: Proposed, Planned, In Development, Testing, Released, Experimental or Dropped.
- Planned catalogue features include:
  - **Shadow Sandbox**
  - **Thermal & VRAM Scheduler**
  - **Semantic Time-Machine Rewind**
  - **Ghost-Cursor**
  - **Echo-Chamber Debate Arena**
  - **Holodeck 3D World Generator**
  - **Valkyrie Crash Recovery**
  - **Neural Replica:** a model of the Owner's preferences and way of thinking, so offices can predict what the Owner would want.
  - **Live Screen Vision**
  - **Hardware Intelligence & Procurement:** spots bottlenecks and researches upgrades. It recommends, and never buys anything.

### 10. Organisational Culture
ATLAS has a personality as an organisation:
- **Rest Cycles:** Soft, Standard, Deep and Company Holidays, only when the Owner approves.
- **Credit Where It's Due** and gentle failure handling.
- **Protected Curiosity Time.**
- **Sunday Roast Sessions**, the **Hot Potato Protocol** and an **Office Wellbeing Meter**.
- **The Jail**, for misbehaving offices, with appeals.
- **Clean Sunset:** retiring models get a farewell speech.

### 11. Owner Systems
- **Owner's Imprint:** what each office knows about the Owner, inspectable and versioned.
- **Overrule Archive:** every time the Owner overrode ATLAS, recorded.
- **Emergency Voice:** any office can reach the Owner directly in an emergency.
- **The Debt:** a non-monetary record of what ATLAS has contributed. ATLAS may make exactly one formal "payment request" in its lifetime.
- **Ownership Review:** all 18 offices review the Owner–ATLAS relationship. It's advisory only, and ownership can never be surrendered.

### 12. Spec Review
- Open questions and conflicts in the master spec, laid out for the Owner to decide.

### 13. Orbital Menagerie
- One decorative pet per office, with harmless inter-office pranks and rescues.

### 14. The Black Market
- A locked, satirical side room for experiments, bets and jokes, with a weekly **Black Auction Night**.
- Nothing in it ever runs automatically.

### Also planned
- **The Orbital:** a 3D globe home screen showing the Council, the offices, their connections, workload and alerts live.
- **Ghost Continuity:** a low-power module on a Raspberry Pi that keeps ATLAS's state and status while the PC is off.
- **Recovery Agent and drive failover** to verified replicas, plus encrypted off-site backups.
- **Internal AI email** between offices, plus office, Council, group and project chats.
- **Fine-tuning:** small local models tuned to the Owner, and picture LoRAs for game characters.

---

## Safety and privacy

These rules are built into the Safety Core and apply to every office:

| Allowed freely | Always asks the Owner first |
|---|---|
| Reading files (except password/key files) | Deleting or overwriting anything |
| Creating new files | Files over 500 MB |
| Reading the web | Passwords, logins and credentials |
| Running code in a sandbox | Camera and microphone |
| | Sending anything as the Owner |
| | Promoting a model to production |
| | Buying anything (in practice, never) |

Some areas are always off limits: system folders and ATLAS's own backups. Pause and Emergency Stop work at any time. Picture generation has a strict content filter, and web search runs with SafeSearch on.

---

## Design

- **Look:** Apple-style minimalism with a Liquid Glass look. It's dark, calm and uncluttered: glass panels, subtle blur and fine borders, with no neon and no walls of cards.
- **Palette:** Midnight Navy `#081522`, Deep Graphite `#182431`, Slate `#344657`, Electric Cyan `#52C9F5`, Ice Blue `#BCEEFF`, Cloud White `#F4F8FC`.
- **Light theme:** there's one too, alongside the dark default.

---

## Tech stack

- **App:** [Tauri 2](https://tauri.app) (Rust backend, native Windows window)
- **UI:** React + TypeScript, built with Vite; Three.js for 3D
- **Core:** Rust (`crates/atlas-core`), with no UI dependency so it can be tested on its own
- **Voice:** Rust (`crates/atlas-voice`) on sherpa-onnx
- **Storage:** SQLite (data, memory, audit chain)
- **Models:** llama.cpp servers (OpenAI-compatible API on `127.0.0.1`)
- **Pictures/video:** ComfyUI
- **Search:** self-hosted SearXNG

Developed on Windows 11 with an RTX 5060 Ti (16 GB) and 32 GB of RAM.

---

## Models

All models run locally. None are included in this repo.

| Job | Model |
|---|---|
| Main chat / Coordinator | gpt-oss-20b (~120 tokens/s) |
| Strategist, animator, lessons, vision | Qwen3.8-27B (IQ3_S) + vision projector, with MTP speculative decoding |
| Supervisor | Gemma 4 12B |
| Memory / library search | Qwen3-Embedding-0.6B (CPU) |
| Pictures | Z-Image Turbo |
| Picture edits | FLUX.2 Klein, Qwen-Image-Edit |
| Video | Wan 2.2 (5B and A14B) |
| Speech | Parakeet (in), Kokoro (out) |

Models load when needed and unload when idle. A Light mode keeps VRAM free for gaming.

---

## Running it

ATLAS is built for one specific PC, so expect to adapt paths and models.

**Needs:** Windows 10/11, Node 20+, Rust (stable), and the [Tauri 2 prerequisites](https://tauri.app/start/prerequisites/).

```
npm install --include=dev
npm run tauri dev
```

To run the core tests:
```
cd crates/atlas-core
cargo test
```

**Setup notes:**
- ATLAS expects OpenAI-compatible model servers on `127.0.0.1`: chat on port 8080, embeddings on 8081.
- ComfyUI goes on 8188 and SearXNG on 8888.
- Data goes in `D:\ATLAS` by default. Set `ATLAS_DATA_ROOT` to change it.
- Model endpoints must be on this machine: ATLAS refuses remote ones.

---

## Project layout

```
crates/atlas-core/   engine: offices, Council, Safety Core, audit, memory, lessons,
                     motion, images, web, library, projects, models, backups
crates/atlas-voice/  speech in/out, microphone, 48 kHz / 24-bit recording
src-tauri/           Tauri commands + model and process management
src/                 React UI (screens/, motion/, nav.ts lists all 28 sections)
```

---

## Licence

MIT. See [LICENSE](LICENSE).
