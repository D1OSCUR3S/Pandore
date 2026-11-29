# Documentation cleanup report

Audit of the documentation on `origin/dev` at commit `e974825` (fetched
2026-11-29). Phase A (read-only audit) and Phase B (this report) only. Nothing
else was changed. Every item below waits for the owner's answer.

## 0. Before reading: state of the checkout

- The local checkout in `/home/user/pandore` is **not** the project described
  in the task. Local `dev` is at `552d554`, the old GPL fork (Swift sources
  under `Sources/Vorssaint/`, `docs/ADDON-SPEC.md`, ADR-numbered
  `docs/DECISIONS.md`, `CLAUDE.md` describing a Vorssaint fork). `git fetch`
  showed `origin/dev` was force-updated (`552d554...e974825 (forced update)`)
  to the independent MIT project (Rust core, `docs/core/` to `docs/native/`).
- Switching the working tree (`git checkout --detach origin/dev`) was refused
  by the session's permission check. So the audit read `origin/dev` through
  `git show` and `git ls-tree` only. No old-fork source file was read; only its
  `README.md`, `docs/ROADMAP.md` and a few doc lines were seen before the
  mismatch was noticed.
- This report is written at `docs/CLEANUP-REPORT.md` of the stale checkout, as
  an untracked file. It will follow a later checkout of `origin/dev` (no file of
  that name exists there). Phase C needs the working tree on `origin/dev`, and
  the local branch `dev` (`552d554`, old fork, not on the remote any more) must
  not be lost. That is the owner's call (section 8).
- `docs/DECISIONS.md` on `origin/dev` has **no numbered ADRs** ("no numbered
  entries", `CLAUDE.md:22`). The rule "accepted ADR text is never rewritten" is
  applied here to every entry under "Decided".

---

## 1. Summary

25 Markdown files (430 KB), 182 tracked files in total. 131 relative links, 0
broken. 0 em or en dashes. 0 `TODO`, `TBD`, `FIXME`.

| Category | Findings |
|---|---|
| a. Contradictions between docs | 12 |
| b. Stale statements | 27 |
| c. Open questions, orphaned or unrecorded (table 2c, 25 rows) | 18 |
| d. Proposal groups from findings (3 not applied at all) | 8 |
| e. Duplication and overlap | 8 |
| f. Orphans and placeholders | 5 |
| g. Naming and structure | 7 |
| h. Broken links and references | 3 (0 broken links, 3 dangling references) |
| i. Policy checks | 6 |
| j. Terminology | 6 |
| k. Spike material | 3 |
| l. Step 7 | 4 |
| m. Manual checklists | 7 |
| n. Navigation | 4 |
| **Total** | **118** |

Proposals: 9 S, 19 R, 18 D (section 3).

---

## 2. Findings

Line numbers are those of the files on `origin/dev`.

### 2a. Contradictions between docs

| Id | File:line | What is wrong | Evidence |
|---|---|---|---|
| A1 | `docs/ROADMAP.md:65`, `:80`, `:99`; `README.md:16` | Steps 3 and 4 "awaiting review", Step 5 "awaiting manual verification and review" | `docs/wasm/WASM-PLAN.md:25` "Step 3 is treated as reviewed"; `docs/native/NATIVE-PLAN.md:24-25` "Step 4 findings: Validated by the owner in chat on 2026-11-26 ('Je valide, continue')", "Step 5 findings: Validated the same way" |
| A2 | `docs/DECISIONS.md:223-233` | "Native addon contract" is an open question | `docs/native/NATIVE-PLAN.md:3-5` plan validated 2026-11-26 ("Oui, tout validé"); `CLAUDE.md:54-56` code in `addons-native/` allowed "Step 6 plan validated by the owner"; `docs/ARCHITECTURE.md:119-139` describes the contract as built |
| A3 | `docs/DECISIONS.md:245-250` | "Build entry point for the shells" open | `CLAUDE.md:84-92`, `README.md:46-68` give `shells/macos/build.sh` as the command; `docs/shell/OPEN-QUESTIONS-STEP5.md:4-7` S1 validated |
| A4 | `docs/DECISIONS.md:258-262` | "Addon removal and update" fully open | `docs/native/OPEN-QUESTIONS-STEP6.md:75-78` owner answer for removal, 2026-11-28; `docs/native/NATIVE-FINDINGS.md:267-286` uninstall built |
| A5 | `docs/DECISIONS.md:196-197` | "Native addons ... are installed disabled with a notice until the native tier exists" | The native tier exists: `docs/ROADMAP.md:119`, `docs/native/NATIVE-FINDINGS.md:87-94` (NC2) |
| A6 | `docs/DECISIONS.md:212-213` | "The model, the node list and the limits are decided in specs/MANIFEST.md section 5" | `docs/specs/MANIFEST.md:495-563` has no limits; `docs/wasm/WASM-FINDINGS.md:183-185` says the same |
| A7 | `docs/DECISIONS.md:50-59` | The MediaRemote exception does not say it borrows an Apple tool's access | `docs/native/NATIVE-FINDINGS.md:310-313`: "that weakens a macOS restriction, so the option is stopped, as the Step 6 rules require", then `:321` the owner decided the exception |
| A8 | `docs/native/NATIVE-FINDINGS.md:325-329` | "Read only: no controls are shown for that source" | Same file `:347-349` and `docs/DECISIONS.md:53-56`: controls allowed when `media.control` is granted |
| A9 | `docs/native/NATIVE-MANUAL-CHECKS.md:53`, `:54` | Item 16: "Deezer and other non-scriptable apps are not read"; item 16b: "no control buttons (DECISIONS.md exception)" | `docs/DECISIONS.md:50-56`; item 17 (`:55`) "works with Spotify, the Music app and Deezer (system route)" |
| A10 | `docs/ARCHITECTURE.md:166-171` | "How badges are computed is open" | `docs/DECISIONS.md:98-101` spec sections 2 to 7 decided; `docs/specs/MANIFEST.md:376-423` |
| A11 | `docs/specs/MANIFEST.md:7-11` vs `:15-18`, `:73` | Status says "proposed now reads as decided"; the reading guide says "Proposed ... not a decision until ... written in DECISIONS.md"; `:73` "How it applies per tier is open" while section 7 is decided | Same file |
| A12 | `CLAUDE.md:63-64` | Every dependency "listed with its license in `docs/core/CORE-PLAN.md`" | `libc` is listed only in `docs/native/NATIVE-PLAN.md:569-576`; `docs/core/CORE-PLAN.md:413-420` lists six crates. Same claim in a code comment, `Cargo.toml:23` (report only) |

### 2b. Stale statements

| Id | File:line | What is wrong | Evidence |
|---|---|---|---|
| B1 | `docs/ROADMAP.md:5` | "Nothing has started." | Steps 0 to 6 have status lines (`:20` to `:128`) |
| B2 | `docs/ROADMAP.md:56` | "Open: whether the spike code is kept or discarded." | `docs/DECISIONS.md:159-165` decided: discarded |
| B3 | `docs/ROADMAP.md:71` | "Open: addon removal and update" | Removal answered, A4 |
| B4 | `docs/ROADMAP.md:88-89` | "music was not built" | Built as a native addon: `addons-native/music/`, `docs/ROADMAP.md:119` |
| B5 | `docs/ROADMAP.md:119-128` | Step 6 status omits uninstall, the package hash, the Now Playing exception and the owner's manual results | `docs/native/NATIVE-FINDINGS.md:267-360`; `docs/native/NATIVE-MANUAL-CHECKS.md:38-55` |
| B6 | `docs/ROADMAP.md:134-144` | Step 7 has no status line | Every other step has one |
| B7 | `docs/ARCHITECTURE.md:3-6` | "There is no code yet, so this document describes what is intended, not what exists." | Same file `:8-13` and `:58-139` describe what exists |
| B8 | `docs/ARCHITECTURE.md:136-138` | Hash of the binary only | `docs/native/NATIVE-FINDINGS.md:332-340`: every package file is pinned (`package_sha256`) |
| B9 | `docs/ARCHITECTURE.md:115-139` | No mention of uninstall or of optional grant toggles in the addon list | `docs/native/NATIVE-FINDINGS.md:273-283`, `:357-360` |
| B10 | `docs/specs/MANIFEST.md:11` | "Nothing here is implemented yet." | `crates/pandore-core/src/manifest.rs:1` implements section 2 |
| B11 | `docs/specs/MANIFEST.md:49`, `:52`, `:53` | File format "open"; native contract "open, Step 6"; bridge "open, Step 2" | `docs/DECISIONS.md:102-103` (TOML), `:107-114` (bridge) |
| B12 | `docs/specs/MANIFEST.md:206`, `:222` | Examples use `api` `>=1.0.0, <2.0.0` | Host API is `0.1.0`: `docs/DECISIONS.md:174-176`; such a manifest reads "does not work" (`docs/core/CORE-FINDINGS.md:114-117`) |
| B13 | `docs/specs/MANIFEST.md:125`, `:162`, `:225` | `binaries[].entry` "meaning open" | `docs/ARCHITECTURE.md:125` `pandore-process-1`; not in DECISIONS (P5) |
| B14 | `docs/specs/MANIFEST.md:356`, `:366-367` | Providers of `process.pty`, `media.*` | `crates/pandore-core/data/catalog.toml` has provider `os` (N4, validated in a working file only) |
| B15 | `docs/specs/MANIFEST.md:428-429` | "Today no shell exists" | `shells/macos/` |
| B16 | `docs/specs/MANIFEST.md:658-659` | Quarantine numbers "none are proposed now" | `docs/DECISIONS.md:185-186`: 3 failures in 10 minutes |
| B17 | `docs/specs/MANIFEST.md:698-709` | WASM runtime "No answer proposed" | `docs/DECISIONS.md:116-124` |
| B18 | `docs/DECISIONS.md:79-80` | Reference addons "planned" | All five exist: `addons/notes`, `addons/metrics`, `addons/ai-chat`, `addons-native/terminal`, `addons-native/music` |
| B19 | `docs/DECISIONS.md:116` | Heading "WASM runtime for Step 3" | Used unchanged in Steps 4 to 6 (`docs/wasm/WASM-PLAN.md:23`, G1, not recorded) |
| B20 | `docs/DECISIONS.md:201-202` | "The core exists in `crates/` (Step 3, awaiting review)." | Steps 4 to 6 also exist |
| B21 | `docs/DECISIONS.md:34` | "Stated by the project owner, 2026-11-25." heads the whole Decided section | Entries dated 2026-11-26 (`:134-135`) and 2026-11-29 (`:50-56`) |
| B22 | `docs/reference/vorssaint-notch.md:158-159` | Points to the open question "First spike" in DECISIONS.md | No such heading in `docs/DECISIONS.md` |
| B23 | `docs/shell/SHELL-FINDINGS.md:82` | "the status item" in "What was built" | Removed, same file `:134` |
| B24 | `docs/shell/SHELL-MANUAL-CHECKS.md:19-20` | "import a package folder (see items 30 and 34)" for AI chat and quarantine | Item 30 is full screen, 34 is screen lock; AI chat is item 37; no quarantine item exists |
| B25 | `docs/shell/OPEN-QUESTIONS-STEP5.md:133-137` | S14 "selector row" shown as the answer | Replaced by circles, `:73-75` and `docs/shell/SHELL-FINDINGS.md:135-141` |
| B26 | Plans: `docs/spikes/first-spike-plan.md:5`, `docs/core/CORE-PLAN.md:4`, `docs/wasm/WASM-PLAN.md:3`, `docs/shell/SHELL-PLAN.md:5-6` | "Nothing is built", "No shell file exists yet": true when written, read as current | No banner marks them as history |
| B27 | `docs/shell/SHELL-PLAN.md:115`, `:394`, `:401` | `scripts/check-l10n.sh`, `shells/macos/Tests/Fixtures` | Built as `shells/macos/scripts/check-l10n.swift` and `shells/macos/Tests/PandoreShellTests/Fixtures/` (departure recorded in `docs/shell/SHELL-FINDINGS.md:92-95`) |

Code comments that disagree with docs (reported, not to fix here):
`crates/pandore-core/data/platforms.toml:5` "No entry is verified yet: no shell
exists"; `Cargo.toml:23` (A12).

### 2c. Open questions

Status: **answered (where)**, **open**, **unrecorded** (answered by the owner in
a working file, not in DECISIONS.md), **orphaned** (open, but not in
DECISIONS.md "Open questions"), **duplicated**.

Open questions in `docs/DECISIONS.md`:

| Question | Line | Status |
|---|---|---|
| Widget vocabulary for WASM addons | `:210-221` | Open. Partly answered in working files, unrecorded: limits and palette (W6, W10), focus S6 (waits for shell manual checks 14 to 16), whole tree S8. Grid node N6 deferred |
| Native addon contract | `:223-233` | Unrecorded: N1 to N3, N2 (`docs/native/OPEN-QUESTIONS-STEP6.md`). Duplicated in `docs/specs/MANIFEST.md:711-716` |
| Linux and Windows shells | `:235-243` | Open (Step 7) |
| Build entry point for the shells | `:245-250` | Unrecorded for macOS: S1, Step 6 edit 8. Still open: CI, universal binary, distribution signing |
| Dependency licenses: enforcement | `:252-256` | Open |
| Addon removal and update | `:258-262` | Removal unrecorded (N8 answer 2026-11-28). Update open. Duplicated in `docs/specs/MANIFEST.md:54-55`, `:313-314`, `:663`, `:734-735`, `docs/core/CORE-PLAN.md:354-368` |
| WASM runtime and module format, long term | `:264-267` | Open. Duplicated in `docs/specs/MANIFEST.md:698-709` |

Working-file question sets:

| File | Questions | Status |
|---|---|---|
| `docs/core/OPEN-QUESTIONS-STEP3.md` | Q1 to Q18 | Answered, recorded in `docs/DECISIONS.md:126-141`, `:167-199`. Not recorded: Q5 storage size limit (orphaned, "no size limit per addon is defined", `:77-78`); Q17 note that license texts must ship with a binary (`:24`) |
| `docs/wasm/OPEN-QUESTIONS-STEP4.md` | W1 to W13 | Unrecorded (owner, 2026-11-25, `:9-12`) |
| same | W14 redirects | Answered in code by the shell (`docs/shell/SHELL-PLAN.md:326`), proposed as SHELL edit 6, unrecorded |
| same | W15 response headers, W16 blocking services | Orphaned |
| `docs/shell/OPEN-QUESTIONS-STEP5.md` | S1 to S16 | Unrecorded (owner, 2026-11-26). S7 and S14 changed by owner feedback |
| same | S10 `system.metrics` on macOS | Orphaned: owner's choice among three options pending (`docs/shell/SHELL-FINDINGS.md:226-234`, edit 7) |
| same | S11 full-screen rule | Answered, behaviour unverified |
| same | S17 keyboard and VoiceOver access without a menu bar item | Orphaned, "the owner decides" (`:77-81`) |
| `docs/native/OPEN-QUESTIONS-STEP6.md` | N1 to N16 | Unrecorded (owner, 2026-11-26) |
| same | N6 grid node | Orphaned (deferred) |
| same | N11 package format | Interim answer (folder). Spec section 8 still open (`docs/specs/MANIFEST.md:679-680`) |
| `docs/native/NATIVE-FINDINGS.md:243-265` | Gatekeeper block reads as a hang | Answered by owner (option 3, 2026-11-28), unrecorded |
| `docs/specs/MANIFEST.md:667-735` (section 8) | File format | Answered (`docs/DECISIONS.md:102-103`), text not updated |
| same | Capability granularity, optional degradation | Orphaned (proposed, never validated; not in DECISIONS) |
| same | Trust and signing | Answered for native in N10, unrecorded; open for WASM |
| `docs/core/CORE-FINDINGS.md:93-95` | Lock-only crates | Orphaned, unclear |
| `docs/core/CORE-FINDINGS.md:118-123` | Capability versioning per capability (gap 5) | Orphaned |
| `docs/wasm/OPEN-QUESTIONS-STEP4.md:84-92` | W9 label parameters | Answered "none in Step 4", "needs an owner call before a numeric display": orphaned for later |

18 orphaned or unrecorded items above are not visible from `docs/DECISIONS.md`,
which `README.md:93` presents as holding "the open questions".

### 2d. Proposed DECISIONS.md edits from findings

| Source | Edits | Status | Evidence |
|---|---|---|---|
| `docs/spikes/first-spike-findings.md:317-344` | 1 to 7, plus ROADMAP Step 1 status | Applied to DECISIONS.md: 1 (`:107-114`), 2 (`:264-267`), 3 (`:143-150`, `:252-256`), 4 (`:245-250`), 5 (`:126-131`, `:210-221`), 6 (`:159-165`), 7 (`:21-28`, `:84-85`); ROADMAP `:26` | Text match |
| `docs/spikes/first-spike-findings.md:241-277` | Spec gaps 1 to 11 | 1 to 10 applied to DECISIONS.md (`:128-141`, `:172-199`), **not** to `docs/specs/MANIFEST.md`; 11 (package assembly) not applied | Text match |
| `docs/core/CORE-FINDINGS.md:167-205` | Edits 1 to 5 | Applied (`docs/DECISIONS.md:102-103`, `:136-141`, `:152-157`, `:159-199`) | Text match |
| `docs/core/CORE-FINDINGS.md:99-165` | Spec gaps 1 to 17 | 1, 8, 16 applied to DECISIONS.md, not to the spec; 9 and 15 answered by G3 (unrecorded); others not applied; lock-only crates unclear | Text match |
| `docs/wasm/WASM-FINDINGS.md:214-245` | Edits 1 to 11, spec gaps 1 to 11 | **Not applied** | `grep -c` in DECISIONS.md: `timer` 0, `MiB` 0, `color` 0, `redirect` 0 |
| `docs/shell/SHELL-FINDINGS.md:290-314` | Edits 1 to 9 | **Not applied**, except the `header` node (edit 8 part, `docs/DECISIONS.md:133-135`, `docs/specs/MANIFEST.md:525-528`) | `io.github` 0 in DECISIONS.md |
| `docs/native/NATIVE-FINDINGS.md:204-231` | Edits 1 to 12, spec gaps 1 to 9, uninstall rule (`:284-286`) | **Not applied** | `pandore-process-1` 0, `uninstall` 0, `libc` 0 in DECISIONS.md |
| `docs/native/NATIVE-FINDINGS.md:321` | Now Playing exception | Applied (`docs/DECISIONS.md:50-59`) | Commits `4c7b456`, `a97dc8b` |

### 2e. Duplication and overlap

| Id | Topic | Where | Proposed single source |
|---|---|---|---|
| E1 | Step status | `README.md:13-20`, `CLAUDE.md:8-17`, `docs/ARCHITECTURE.md:8-13`, `docs/ROADMAP.md` | `docs/ROADMAP.md` (owner rule); others point to it |
| E2 | Build and test commands | `README.md:28-68`, `CLAUDE.md:67-92`, `docs/DECISIONS.md:152-157`, every findings file | `CLAUDE.md` for the command list, DECISIONS.md for what is decided; README keeps a short copy |
| E3 | Clean-room policy | `README.md:108-111`, `CLAUDE.md:44-50`, `docs/DECISIONS.md:47-49` | `docs/DECISIONS.md` (CLAUDE.md adds agent rules) |
| E4 | "Not a sandbox" | `README.md:70-74`, `CLAUDE.md:13-15`, `docs/ARCHITECTURE.md:123`, `docs/ROADMAP.md:131-132`, `docs/native/NATIVE-FINDINGS.md:12-15` | DECISIONS.md once NATIVE edit 2 is decided; until then NATIVE-FINDINGS |
| E5 | "Kept from the earlier design" | `docs/DECISIONS.md:82-94`, `docs/ARCHITECTURE.md:173-187` | DECISIONS.md |
| E6 | Widget vocabulary and limits | `docs/specs/MANIFEST.md:495-563`, `docs/wasm/WASM-PLAN.md:120-168`, `docs/wasm/WASM-FINDINGS.md:101-123`, `docs/shell/SHELL-PLAN.md:256-316` | Spec section 5 (after the owner's decision, P3) |
| E7 | Host call error codes `-1` to `-11` | `docs/wasm/WASM-PLAN.md:101-108`, `docs/native/NATIVE-FINDINGS.md:138` | Not in the spec; spec once decided |
| E8 | Limits and deadlines | `docs/wasm/OPEN-QUESTIONS-STEP4.md:94-102`, `docs/wasm/WASM-FINDINGS.md:114-135`, `docs/native/OPEN-QUESTIONS-STEP6.md:47-50`, `docs/native/NATIVE-FINDINGS.md:219-220` | DECISIONS.md once decided |

Plans, open-question files and findings overlap by design (plan, then answers,
then results). Recommendation in section 5: keep them, mark them as history.

### 2f. Orphans and placeholders

| Id | File:line | What | Evidence |
|---|---|---|---|
| F1 | `spikes/first-spike/README.md` | No Markdown file links to it | Inbound link count 0; `README.md:76` names the folder in backticks only |
| F2 | `docs/spikes/FIRST-SPIKE-MANUAL-CHECKS.md` | One inbound link, three clicks from README | Only `docs/spikes/first-spike-findings.md:5` links it |
| F3 | `docs/specs/MANIFEST.md:467-473`, `:747` | "Music (WASM)" worked example and section 9 row | Music is a native addon now; the example is marked hypothetical (`:427-429`) |
| F4 | `docs/wasm/OPEN-QUESTIONS-STEP4.md`, `docs/core/OPEN-QUESTIONS-STEP3.md` | Fully answered question files | Banners `:7-12`, `:6-10` |
| F5 | All docs | No empty file, no `TODO`, `TBD`, `FIXME`, no template text. "placeholder" appears only as a field or a test host name | `grep -rnwiE 'TODO\|TBD\|FIXME\|placeholder'` |

### 2g. Naming and structure

| Id | Where | What |
|---|---|---|
| G1 | `docs/spikes/first-spike-plan.md`, `first-spike-findings.md` | Lowercase, while every other step file is uppercase, including `docs/spikes/FIRST-SPIKE-MANUAL-CHECKS.md` |
| G2 | H1 titles | Four patterns: "Rust core: plan for Step 3", "Step 5: macOS shell plan", "Native tier: plan for Step 6", "First spike: plan" |
| G3 | File names | Plans and findings named by topic (`CORE-PLAN`), question files by step number (`OPEN-QUESTIONS-STEP3`) |
| G4 | Status vocabulary | "reviewed by the owner", "findings reviewed", "implemented, awaiting review", "validated", "decided", "proposed", "seen by the agent", "Pass", "Fails sometimes", "Issue", "Not tested", "Verified". No defined list |
| G5 | `docs/native/NATIVE-MANUAL-CHECKS.md:61-62` | Row 24 comes before row 23 |
| G6 | No front matter anywhere | Consistent, no change needed. Heading levels: no skipped level in any file (checked by script) |
| G7 | `CLAUDE.md:31-42` | Documents listed as code spans, not links (README uses links). Fine for agents, noted only |

### 2h. Broken links and references

131 relative links and image sources checked against the `origin/dev` tree,
with GitHub-style anchors: 0 broken. External links (Apple documentation,
upstream URL) were not fetched.

| Id | File:line | Reference to something that does not exist |
|---|---|---|
| H1 | `docs/ROADMAP.md:32-33`, `:44`, `:51-55` | Open questions "Compatibility badges", "First spike", "Rust to Swift bridge", "WASM runtime", "Build entry point", "Dependency licenses": none is an open question any more; "Compatibility badges" and "First spike" are no heading at all |
| H2 | `docs/reference/vorssaint-notch.md:158-159` | Open question "First spike" (B22) |
| H3 | `docs/specs/MANIFEST.md:283`, `:378`, `:730` | Open question "Compatibility badges" in DECISIONS.md |

### 2i. Policy checks

| Id | Check | Result |
|---|---|---|
| I1 | "Vorssaint" outside the reference notes | `README.md:79-81` (one-line mention with URL, link to notes), `README.md:105`, `CLAUDE.md:15-17` (second one-line mention with URL), `CLAUDE.md:42`, `docs/DECISIONS.md:27`, `:41-43` (the decision), `docs/ARCHITECTURE.md:149` (file name in a link). Grep check rows: `docs/core/CORE-FINDINGS.md:73`, `docs/wasm/WASM-FINDINGS.md:176`, `docs/spikes/first-spike-plan.md:345`. All are pointers allowed by `docs/DECISIONS.md:41-44`. The mention exists twice (README and CLAUDE.md) |
| I2 | GPL | `docs/DECISIONS.md:39-41` (removal statement), `:148` and `docs/spikes/first-spike-findings.md:232` (dependency policy), `docs/reference/vorssaint-notch.md:3` (upstream license). No GPL claim about Pandore. `LICENSE` is MIT, "Copyright (c) 2026 D1OSCUR3S". No placeholder copyright |
| I3 | Em and en dashes | 0 in all 25 files |
| I4 | Non-English prose | `docs/native/NATIVE-PLAN.md:4-5`, `:24`: owner quotes in French ("Oui, tout validé", "Je valide, continue"). `:421-423`: proposed French UI string (localization content, acceptable) |
| I5 | Security wording | `docs/specs/MANIFEST.md:163` "The host is the only way out of the sandbox" (WASM). No test or audit of wasmi isolation is cited for Pandore. Every native-tier statement says "not a sandbox" correctly |
| I6 | "Verified" without owner confirmation | `README.md:22-23`, `:46-47`; `CLAUDE.md:69`, `:84-85`; `docs/ROADMAP.md:67`, `:82`, `:102-106`, `:122-127`. Backed by agent-run commands with output in the findings files, not by owner checks |

### 2j. Terminology

| Id | Term | Variants found | Spec term |
|---|---|---|---|
| J1 | Addon | "addon" everywhere; "module" for an addon in `docs/ARCHITECTURE.md:107-108`, `docs/shell/SHELL-FINDINGS.md:136-139`, `:160`, `docs/shell/SHELL-MANUAL-CHECKS.md` items 3, 15d; "plug-in" only in `docs/core/CORE-PLAN.md:96` (a tier) and Apple quotes. "module" also means a WASM file | addon |
| J2 | Lifecycle states | Spec 3 states (`docs/specs/MANIFEST.md:625-629`: enabled, disabled, quarantined); `docs/core/CORE-PLAN.md:248-249` 8 states; code 9 (`crates/pandore-core/src/lifecycle.rs:10-20`: Discovered, Validated, Rejected, AwaitingConfirmation, Starting, Running, Disabled, Failed, Quarantined); UI "Not installed", "Enabled" (`docs/shell/SHELL-MANUAL-CHECKS.md` items 4, 7) | 3 states, out of date |
| J3 | Badge states | "works", "partial", "does not work", "no binary", "unknown"; keys `does-not-work`, `no-binary`. Consistent | as found |
| J4 | Quarantine | "crash-guard quarantine" and "download quarantine" defined in `docs/native/NATIVE-PLAN.md:10-15`; elsewhere bare "quarantine" | not defined in the spec |
| J5 | Capability provider | Spec: core, shell (`docs/specs/MANIFEST.md:294-295`); code: core, shell, open, os (`catalog.toml`); W1: "policy in core, service in shell" | core, shell |
| J6 | Confirmation | "confirmation", "import confirmation" (spec), "confirmation sheet" (`docs/ROADMAP.md:132`, `docs/native/NATIVE-FINDINGS.md:13`), "confirmation window" (7), "the sheet" (3) | confirmation |

### 2k. Spike material

| Id | What | Evidence |
|---|---|---|
| K1 | Code discarded, folder kept read-only until Step 3 is reviewed, then deleted | `docs/DECISIONS.md:159-165`; agrees: `README.md:76-77`, `CLAUDE.md:57-58`, `spikes/first-spike/README.md:3`, `:8`. Disagrees: `docs/ROADMAP.md:56` ("Open") |
| K2 | Whether Step 3 counts as reviewed decides the deletion | A1: `docs/wasm/WASM-PLAN.md:25` "treated as reviewed" |
| K3 | Nothing says whether `docs/spikes/*.md` stay after the folder is deleted. `Cargo.toml:35` points to `docs/spikes/first-spike-findings.md` | Source of the `opt-level` and wasmi feature rules |

### 2l. Step 7

| Id | File:line | Statement |
|---|---|---|
| L1 | `docs/ROADMAP.md:134-144` | No status line |
| L2 | `docs/native/NATIVE-PLAN.md:335` | "ELF and PE come in Step 7." (assumes scope of a step not started) |
| L3 | `README.md:7-8`, `docs/ARCHITECTURE.md:18` | "A Rust core shared by every OS": direction, reads as fact in the README tagline. Nothing claims Linux or Windows support; statuses say "Linux and Windows not verified" |
| L4 | `CLAUDE.md` | No mention of Step 7 or of the platform scope |

### 2m. Manual checklists

| Id | File | Filled | Empty | Notes |
|---|---|---|---|---|
| M1 | `docs/spikes/FIRST-SPIKE-MANUAL-CHECKS.md` | 13 of 21 rows (3, 4, 13, 14, 16, 18 and retests 3b to 5b by the owner; 5 "not reported"; 10 to 12 "not tested") | 8 (1, 2, 6, 7, 8, 9, 15, 17); machine table empty | Swipe residue (13) retested in shell item 29, empty |
| M2 | `docs/shell/SHELL-MANUAL-CHECKS.md` | 0 of 50 rows | 50; machine table empty | 10 rows "seen by the agent" only |
| M3 | same `:19-20` | Wrong item numbers | | B24 |
| M4 | same | No quarantine check | | Planned in `docs/shell/SHELL-PLAN.md:418` |
| M5 | `docs/native/NATIVE-MANUAL-CHECKS.md` | 4 of 26 rows by the owner: 2, 4 (partial, a problem, "to run again"), 5 (local package, not the download), 17 | 22; machine table empty | Row 1 is empty although row 2 depends on it |
| M6 | same `:53-54` | Items 16 and 16b | | Contradicted by the exception, A9 |
| M7 | same `:61-62` | Order 24 then 23 | | G5 |

### 2n. Navigation

| Id | What |
|---|---|
| N1 | No `docs/README.md` index |
| N2 | From `README.md`: DECISIONS, ARCHITECTURE, ROADMAP, spec, plans, findings, shell and native manual checks in 1 click; open-question files and first-spike plan and findings in 2; `FIRST-SPIKE-MANUAL-CHECKS.md` in 3; `spikes/first-spike/README.md` not linked |
| N3 | No document says that `docs/ROADMAP.md` owns step status; README, CLAUDE.md and ROADMAP call it "proposed order of work" (`README.md:95`, `CLAUDE.md:34`, `docs/ROADMAP.md:3`) |
| N4 | `CLAUDE.md` (106 lines) is short. Commands match `shells/macos/build.sh` usage (`build|run|test|native-archive`) and `docs/DECISIONS.md:154-157`. Inaccurate: A12. Missing: where step status lives, Step 7 |

---

## 3. Proposed changes

Recommendation column: **yes**, **no**, or **owner**. Nothing here is applied.

### S: safe, mechanical

| Id | File | Change | Reason | What could be lost | Rec. |
|---|---|---|---|---|---|
| S1 | `docs/ROADMAP.md:32-33`, `:44`, `:51-55` | Point each "(open question "X")" to where X lives now: DECISIONS.md heading, or spec section 4 for badges; drop "First spike" | H1 | Nothing | yes |
| S2 | `docs/reference/vorssaint-notch.md:158-159` | Replace the "First spike" open question pointer with ROADMAP Step 2 and the spike findings | H2 | Nothing | yes |
| S3 | `docs/ROADMAP.md:88-89` | "music was not built" to "music was not built as a WASM addon; it is a native addon (Step 6)" | B4 | Nothing | yes |
| S4 | `docs/ARCHITECTURE.md:136-138` | "the SHA-256" to "the SHA-256 of the binary and of every package file" | B8 | Nothing | yes |
| S5 | `docs/ARCHITECTURE.md:107-108` | "module list, and modules the user assigns" to "addon list, and addons the user assigns" | J1 | Nothing (UI labels in quotes elsewhere unchanged) | yes |
| S6 | `CLAUDE.md:63-64` | Add `libc` location: "`docs/core/CORE-PLAN.md` section 6, and `docs/native/NATIVE-PLAN.md` section 12 for `libc`" | A12 | Nothing | yes |
| S7 | `docs/shell/SHELL-MANUAL-CHECKS.md:19-20` | "(see items 30 and 34)" to "(see item 37)" | B24 | Nothing | yes |
| S8 | `docs/native/NATIVE-MANUAL-CHECKS.md:61-62` | Put row 23 before row 24, numbers unchanged | G5 | Nothing | yes |
| S9 | `docs/specs/MANIFEST.md:283`, `:378`, `:730` | "open question "Compatibility badges"" to "the badge question, now decided (DECISIONS.md "Addon specification")" | H3. Wording outside decided rules, but in a decided section: if you prefer, treat as D | Nothing | yes |

Status, 2026-11-29: **S1 to S9 applied** (owner: "applique tous les S"), in a
detached worktree of `origin/dev` at
`/tmp/claude-0/-home-user-pandore/3a0a7095-75be-59d0-9359-f3b1ec77b090/scratchpad/wt`
(the main checkout is still the old local `dev`, section 0). Unstaged, not
committed. 7 files, 25 insertions, 18 deletions. After the change: 132 relative
links, 0 broken; 0 em dashes in the diff.

S8 swapped rows 23 and 24 (`docs/native/NATIVE-MANUAL-CHECKS.md:61-62`). S9
touches sections 3 and 4 of the spec (decided), outside their rules: one
pointer sentence each.

Also fixed in this report: line numbers of five files read in one `cat -n`
call were off by the length of the file before them
(`FIRST-SPIKE-MANUAL-CHECKS.md`, `CORE-FINDINGS.md`, `OPEN-QUESTIONS-STEP4.md`,
`SHELL-MANUAL-CHECKS.md`, `NATIVE-MANUAL-CHECKS.md`). Each reference was
checked against the file.

### R: review needed

| Id | File | Change | Reason | What could be lost | Rec. |
|---|---|---|---|---|---|
| R1 | `docs/ROADMAP.md:3-5` | Replace "Nothing has started." with "Each step has a status line. This file is the source of truth for step status." | B1, N3 | Nothing | yes |
| R2 | `docs/ROADMAP.md:56` | "Open: whether the spike code is kept or discarded." to "Decided: discarded (DECISIONS.md "First spike code")." | B2, K1 | Nothing | yes |
| R3 | `docs/ROADMAP.md:71` | Keep "Open", add: "Removal answered by the owner on 2026-11-28 (native/OPEN-QUESTIONS-STEP6.md N8), not yet in DECISIONS.md." | B3 | Nothing | yes |
| R4 | `docs/ROADMAP.md:67`, `:82`, `:102`, `:122`; `README.md:22`, `:46`; `CLAUDE.md:69`, `:84` | "Verified on" to "Run by the agent on ... (commands and output in <findings file>)". Status words unchanged | I6 | Nothing | yes |
| R5 | `docs/ROADMAP.md:119-128` | Add to Step 6 status: uninstall, package hash, Now Playing exception, owner results for manual checks 2, 4 (partial, to run again), 5, 17 | B5 | Nothing | yes |
| R6 | `docs/ROADMAP.md:134-144` | Add "- Status: not started." Content unchanged (section 7) | B6, L1 | Nothing | yes |
| R7 | `README.md:11-26` | Status paragraph shortened to: what exists per step in one line each, "Step 7 not started", and a pointer to ROADMAP for status. Commands and security note kept | E1, L3 | Wording only; facts stay in ROADMAP | yes |
| R8 | `README.md:91-106` | Add links to `docs/README.md` (index) and to the first spike docs | N2 | Nothing | yes |
| R9 | `CLAUDE.md:8-17`, `:31-42` | Add "Step status: `docs/ROADMAP.md`. Step 7 not started." and the index path | N4, L4 | Nothing | yes |
| R10 | `docs/ARCHITECTURE.md:3-6` | Remove the "There is no code yet" paragraph; the Status section stays | B7 | The sentence "every choice here comes from DECISIONS.md": keep that sentence | yes |
| R11 | `docs/ARCHITECTURE.md:166-171` | "How badges are computed is open" to "Computed as in spec section 4 (decided), in `crates/pandore-core/src/compatibility.rs`" | A10 | Nothing | yes |
| R12 | `docs/ARCHITECTURE.md:115-139` | Add uninstall (imported addons) and optional grant toggles | B9 | Nothing | yes |
| R13 | `docs/specs/MANIFEST.md:7-11` | Add a dated note under Status: what DECISIONS.md settled since (TOML, bridge, wasmi, thresholds, host API 0.1.0, header node) and that the spec text lags; remove "Nothing here is implemented yet." Decided sections not rewritten | A11, B10, B11, B15 to B17 | Nothing | yes |
| R14 | Working files (5 plans, 5 question files, 5 findings, 3 checklists) | One banner line under each H1: "Working file of Step N, history. Decisions: DECISIONS.md. Status: ROADMAP.md." Body unchanged | B26, E-group | Nothing | yes |
| R15 | `docs/README.md` (new) | Index, outline in section 6 | N1 | Nothing | yes |
| R16 | `docs/native/NATIVE-FINDINGS.md:325-329` | Add "(superseded on 2026-11-29: see "Music: Spotify, controls, optional toggles")" | A8 | Nothing | yes |
| R17 | `docs/native/NATIVE-MANUAL-CHECKS.md:53-54` | Items 16 and 16b: expected results updated to the current exception (Deezer read through the system Now Playing, controls when `media.control` is granted) | A9 | The old expectation (keep it in git) | yes |
| R18 | `docs/shell/OPEN-QUESTIONS-STEP5.md:133-137`, `docs/shell/SHELL-FINDINGS.md:82` | Mark S14 and the status item as replaced (one line each) | B23, B25 | Nothing | yes |
| R19 | `docs/shell/SHELL-MANUAL-CHECKS.md` | Add the quarantine check planned in `docs/shell/SHELL-PLAN.md:418` (probe addon, three failures) | M4 | Nothing | owner |

### D: decision or deletion, explicit yes per item

| Id | File | Change | Reason | What could be lost | Rec. |
|---|---|---|---|---|---|
| D1 | `docs/DECISIONS.md` | Record Step 4 answers: G1 to G3 and the 11 edits of `docs/wasm/WASM-FINDINGS.md:214-245` | 2d | Nothing | owner |
| D2 | `docs/DECISIONS.md` | Record Step 5 answers: the 9 edits of `docs/shell/SHELL-FINDINGS.md:290-314`, including your choice for `system.metrics` on macOS | 2d, 2c S10 | Nothing | owner |
| D3 | `docs/DECISIONS.md:223-233` | Replace the open question "Native addon contract" with the 12 edits of `docs/native/NATIVE-FINDINGS.md:204-231` | A2 | The open-question options (kept in git and NATIVE-PLAN) | owner |
| D4 | `docs/DECISIONS.md:258-262` | Removal rule from N8 (2026-11-28); update stays open | A4 | Nothing | owner |
| D5 | `docs/DECISIONS.md:196-197` | Replace "installed disabled ... until the native tier exists" with the current rule (notice only when no native runtime is registered, NC2) | A5 | Nothing | owner |
| D6 | `docs/DECISIONS.md:212-213` or spec section 5 | Either write the four tree limits, palette and event list in spec section 5 (W10, W6, W3), or change the DECISIONS sentence | A6 | Nothing | owner |
| D7 | `docs/DECISIONS.md:116`, `:201-202`, `:79-80`, `:34` | Housekeeping: "for Step 3" to "for Steps 3 to 6" (part of D1); summary line; "planned" to "built"; date line to "dates per entry" | B18 to B21 | Nothing | owner (mechanical, but in DECISIONS) |
| D8 | `docs/DECISIONS.md` "Open questions" | Add the orphaned questions of 2c: S17, `system.metrics` on macOS (if not settled in D2), W15, W16, W9, N6, package format, trust and signing for WASM, Q5 storage limit, lock-only crates, capability versioning; record the Gatekeeper answer | 2c | Nothing | owner |
| D9 | Step status in `docs/ROADMAP.md:65`, `:80`, `:99`, `:119` | You say what is true: Steps 3, 4, 5 reviewed or not (A1). I change no status word without that | A1 | Nothing | owner |
| D10 | `spikes/first-spike/` | Delete per DECISIONS.md once Step 3 is reviewed (D9). Alternative: keep. `docs/spikes/*.md` stay in any case (K3, `Cargo.toml:35`) | K1 to K3 | The runnable spike (still in git history) | owner |
| D11 | All working files | Move to an archive folder: **not recommended**. 25 code and config comments point to them (`Cargo.toml:23`, `:35`; `addons/Cargo.toml:14`; `catalog.toml:4`; `l10n.rs:61`; `lifecycle.rs:2`, `:145`; `manifest.rs:19`, `:25`; `binary.rs:2`; `pandore_native.h:2`; `protocol.rs:2`; `pandore-native/src/lib.rs:4`; `native.rs:6`, `:192`; `Inspector.swift:7`; `NotchRootView.swift:6`; `Services.swift:6`; `Geometry.swift:30`; `build.sh:14`, `:44`; `check-l10n.swift:12`; spike sources), and this cleanup may not edit code | 2e | Accurate code comments | no |
| D12 | `docs/assets/brand/` | Never move: `shells/macos/build.sh:13` reads it at build time | Build input | A working build | no |
| D13 | `docs/spikes/first-spike-plan.md`, `first-spike-findings.md` | Rename to uppercase: **not recommended** (`Cargo.toml:35`, `spikes/first-spike/host/Cargo.toml:12`, `:19`, `addon-counter/src/lib.rs:3` point to them) | G1 | Accurate code comments | no |
| D14 | `docs/specs/MANIFEST.md:163` | Reword "the only way out of the sandbox" to "the only way out of the module" | I5. Decided section | Nothing | owner |
| D15 | `docs/specs/MANIFEST.md` sections 2 to 7 | Apply spec gaps from the findings (api examples `0.1.0`, `entry` meaning, provider `os`, failure kinds, native confirmation fields, lifecycle states) | B12 to B14, J2 | Nothing | owner |
| D16 | `docs/core/OPEN-QUESTIONS-STEP3.md`, `docs/wasm/OPEN-QUESTIONS-STEP4.md` | Remove answered questions: **not recommended**; keep as history with the R14 banner | F4 | The options considered | no |
| D17 | `CLAUDE.md:54-58` | "Code is allowed only where a decision allows it", while the cited permissions are plan validations not in DECISIONS.md. Resolved by D1 to D3, or you say that a validated plan counts | A2 | Nothing | owner |
| D18 | `docs/DECISIONS.md:50-59` | Add the risk sentence of `docs/native/NATIVE-FINDINGS.md:310-313` (borrows an Apple tool's access) to the exception, or leave it | A7 | Nothing | owner |

---

## 4. Contradictions on decisions

None of these is mine to decide. Each lists both sides.

**C1. Status of Steps 3 to 5.**
- `docs/ROADMAP.md:65`: "Status: implemented, awaiting review by the owner"
  (Step 3; same at `:80` for Step 4, `:99` for Step 5).
- `docs/wasm/WASM-PLAN.md:25`: "Step 3 is treated as reviewed."
  `docs/native/NATIVE-PLAN.md:24`: "Validated by the owner in chat on
  2026-11-26 ("Je valide, continue")".
- If reviewed: ROADMAP changes to "reviewed", and the spike folder deletion
  becomes due (C8). If not: WASM-PLAN and NATIVE-PLAN overstate it, and get a
  correction note.

**C2. Native addon contract.**
- `docs/DECISIONS.md:225`: "How native addons work, and how Swift native addons
  fit." listed under "Open questions".
- `CLAUDE.md:55-56`: code allowed in "`addons-native/` (Step 6 plan validated by
  the owner)"; `docs/native/NATIVE-PLAN.md:3`: "Validated by the owner on
  2026-11-26 with every proposal".
- Recording it (D3) makes the code rest on DECISIONS.md. Leaving it open means
  the native tier runs on an undecided contract.

**C3. Build entry point for the macOS shell.**
- `docs/DECISIONS.md:247-248`: "Still open: how the macOS shell consumes the
  core, the `.app` bundle and signing, the single command for contributors".
- `CLAUDE.md:84-92` lists `shells/macos/build.sh build|run|test|native-archive`
  as the commands.
- Recording S1 (D2) makes the commands decided; otherwise CLAUDE.md documents an
  undecided entry point.

**C4. Addon removal.**
- `docs/DECISIONS.md:260-261`: "Whether a WASM addon can be unloaded or replaced
  while the app runs, and what a native addon needs, is open."
- `docs/native/OPEN-QUESTIONS-STEP6.md:75-78`: "Owner's answer, 2026-11-28,
  removal only, both tiers: "Uninstall" for imported addons ...".
- D4 records removal and keeps update open.

**C5. Native addons installed disabled.**
- `docs/DECISIONS.md:196-197`: "Native addons validate, get badges and can be
  confirmed, but are installed disabled with a notice until the native tier
  exists."
- `docs/native/NATIVE-PLAN.md:549` (NC2, validated): the notice "only when no
  native runtime is registered".
- D5 replaces the rule; keeping it leaves a decided rule the code no longer
  follows.

**C6. Tree limits.**
- `docs/DECISIONS.md:212-213`: "The model, the node list and the limits are
  decided in specs/MANIFEST.md section 5".
- `docs/specs/MANIFEST.md:495-563` has no limits; `docs/wasm/WASM-PLAN.md:150-155`
  defines them (W10, validated, unrecorded).
- D6: write them into the spec, or change the DECISIONS sentence.

**C7. Now Playing exception and the Step 6 rule.**
- `docs/DECISIONS.md:52-53`: "loaded by Apple's `/usr/bin/perl` (a process
  macOS still answers)".
- `docs/native/NATIVE-FINDINGS.md:311-313`: "borrowing that tool's access; that
  weakens a macOS restriction, so the option is stopped, as the Step 6 rules
  require."
- The exception was then decided by the owner (`:321`). D18: whether the
  DECISIONS text should state that cost.

**C8. Spike code.**
- `docs/ROADMAP.md:56`: "Open: whether the spike code is kept or discarded."
- `docs/DECISIONS.md:161`: "The spike code is discarded."
- DECISIONS.md is the source of truth, so R2 aligns ROADMAP without changing a
  decision. Listed here because the deletion date depends on C1.

**C9. Badge computation.**
- `docs/ARCHITECTURE.md:169`: "How badges are computed is open."
- `docs/DECISIONS.md:98-101`: spec sections 2 to 7 decided, including badges.
- R11 aligns ARCHITECTURE with DECISIONS.

**C10. How to read the spec.**
- `docs/specs/MANIFEST.md:9`: "In those sections, "proposed" now reads as
  decided."
- `docs/specs/MANIFEST.md:17-18`: "It is not a decision until the owner
  validates it and it is written in DECISIONS.md."
- R13 adds a dated note; changing the reading rule itself is yours.

---

## 5. Proposed target structure for docs/

Recommendation: **no move, no rename**. Add an index, add history banners to
working files, fix statements in place. Reason: 25 code and config comments
point to working-file paths (D11), `docs/assets/brand/` is a build input (D12),
and this cleanup may not touch code.

```text
README.md                       project, status in short, commands, links
CLAUDE.md                       agent rules, commands, where status lives
LICENSE                         read-only
docs/
  README.md                     new: index, status vocabulary, reading order
  DECISIONS.md                  single source: decisions and open questions
  ROADMAP.md                    single source: step status
  ARCHITECTURE.md               single source: what exists and how it fits
  CLEANUP-REPORT.md             this report (keep until the cleanup is done)
  specs/MANIFEST.md             single source: addon specification
  reference/vorssaint-notch.md  reference notes (clean-room)
  spikes/                       Step 2 working files, history
  core/                         Step 3 working files, history
  wasm/                         Step 4 working files, history
  shell/                        Step 5 working files, history
  native/                       Step 6 working files, history
  assets/brand/                 logo files, build input
spikes/first-spike/             code, read-only until D10
```

Mapping: every current file keeps its path. Changes are in content only.

| Topic | Single source | Others |
|---|---|---|
| Decisions, open questions | `docs/DECISIONS.md` | Working files keep options as history |
| Step status | `docs/ROADMAP.md` | README, CLAUDE.md, ARCHITECTURE point to it |
| Current architecture | `docs/ARCHITECTURE.md` | |
| Addon contract (manifest, capabilities, badges, widgets, import, crash guard) | `docs/specs/MANIFEST.md` | Plans and findings |
| Commands | `CLAUDE.md` | README short copy; DECISIONS for what is decided |
| Evidence of a step (commands, output, machine) | That step's findings file | |
| Owner checks | That step's manual checklist | |

Working files stay in place, as history, because: they hold the evidence
(command output, machine, dates) that DECISIONS.md and ROADMAP.md cite; code
comments cite them by path; merging them would lose the trace of who validated
what and when. Answered questions are not removed (D16).

If you still want an archive folder later: `docs/history/<step>/`, with `git
mv`, and a separate code-comment change outside this cleanup.

---

## 6. Proposed docs/README.md (outline)

1. One paragraph: what each top-level doc is for, and the rule "DECISIONS.md
   decides, ROADMAP.md holds status, working files are history".
2. Reading order for a new contributor: README, DECISIONS, ARCHITECTURE, spec,
   ROADMAP, CLAUDE.md.
3. Table of steps: step, status (copied from ROADMAP with a link, no new
   wording), plan, questions, findings, manual checks. Step 7: "not started", no
   files.
4. Status vocabulary, one line each: proposed, validated by the owner (working
   file), decided (in DECISIONS.md), implemented, run by the agent, checked by
   the owner, not started.
5. Terms: addon (not module or plugin), tier, capability provider, badge
   states, lifecycle states (pointer to spec and code), crash-guard quarantine
   versus download quarantine, confirmation.
6. Reference notes and the clean-room policy (link to DECISIONS.md).
7. Assets: `assets/brand/` is a build input, do not move.

---

## 7. Step 7 wording

In `docs/ROADMAP.md`, Step 7, add one line under the heading, before "Needs",
in the same form as the other steps:

```text
- Status: not started.
```

Content of the step unchanged. Places that must agree:

| Place | Today | Change |
|---|---|---|
| `docs/ROADMAP.md:134-144` | No status | Add the line above (R6) |
| `README.md:11-26` | Steps 3 to 6 listed, Step 7 absent | One line "Step 7 (Linux and Windows) is not started." (R7) |
| `CLAUDE.md:8-17` | No mention | Same line (R9) |
| `docs/ARCHITECTURE.md:10-13` | "The Linux and Windows shells do not [exist]." | Add "(Step 7, not started)" |
| `docs/README.md` | Does not exist | Step table row (R15) |
| `docs/DECISIONS.md:235-243` | Open question "Linux and Windows shells" | No change |
| `docs/native/NATIVE-PLAN.md:335` | "ELF and PE come in Step 7." | No change to the body; the R14 banner marks the file as history |

---

## 8. Items you must do yourself

- [ ] Say how the working tree may be moved to `origin/dev` for Phase C (for
      example keep the old local `dev` as a tag or a branch name of your choice,
      then check out `origin/dev`). Local `dev` at `552d554` exists only here.
- [ ] Decide C1: are Steps 3, 4 and 5 reviewed (D9)?
- [ ] Decide the DECISIONS.md items D1 to D8, D14, D15, D17, D18, one by one.
- [ ] Choose for `system.metrics` on macOS (SHELL-FINDINGS edit 7).
- [ ] Choose for S17 (keyboard and VoiceOver access without a menu bar item).
- [ ] Decide the spike folder (D10).
- [ ] Fill the machine table and results of `docs/spikes/FIRST-SPIKE-MANUAL-CHECKS.md`
      (8 empty rows, 3 not tested).
- [ ] Fill `docs/shell/SHELL-MANUAL-CHECKS.md` (50 empty rows, machine table).
- [ ] Fill `docs/native/NATIVE-MANUAL-CHECKS.md` (22 empty rows, machine
      table), and run item 4 again as its row asks.
- [ ] Answer class by class or item by item: for example "apply all S, R1 to
      R18, D10 no".

---

## 9. Not verified, and why

- **Builds and tests**: not run. This container is Linux, and every claim in the
  docs is about macOS 27.0.1 on an Apple M5. Test counts in the findings were
  not re-run.
- **Owner validations "in chat"** (`docs/native/NATIVE-PLAN.md:3-5`, `:24-25`,
  `docs/wasm/OPEN-QUESTIONS-STEP4.md:9`, `docs/shell/OPEN-QUESTIONS-STEP5.md:4-7`):
  recorded by agents, not checkable here.
- **External links**: not fetched (Apple documentation URLs in
  `docs/shell/SHELL-PLAN.md:227-245`, the upstream URL). Clean-room policy for
  the upstream one.
- **Anchors**: checked with an approximation of GitHub's slug rules. No doc uses
  an anchor link today, so the risk is nil.
- **UI wording** ("modules" versus "addons" in the shell): read from docs only;
  `shells/macos/Resources/Localizable.xcstrings` was not read.
- **Which brand assets are used**: `shells/macos/build.sh:13` reads the folder;
  which of the 8 files it takes was not checked.
- **Working tree**: the audit used `git show origin/dev:<path>`; files were not
  checked out, so nothing was opened in an editor or rendered.

---

## 10. Phase C and D log

Applied on 2026-11-29 on top of `origin/dev` (`e974825`), in a detached
worktree, one commit per concern. The old local `dev` (`552d554`) was not
touched. Not pushed: the push was refused by the session's permission check.

| Item | Status | Commit |
|---|---|---|
| Report | applied | `docs: add documentation cleanup report` |
| S1, S2, S9 | applied | `docs: point stale open-question references to their decisions` |
| S3 to S6 | applied | `docs: correct facts and paths in roadmap, architecture and claude` |
| S7, S8 | applied | `docs: fix item order and references in manual checklists` |
| R1, R2, R3, R5 | applied | `docs(roadmap): align step statements with decisions and findings` |
| R4 | applied | `docs: say which results were run by the agent` |
| R6 (and `docs/ARCHITECTURE.md:13`) | applied | `docs(roadmap): mark step 7 as not started` |
| R7 | applied | `docs(readme): shorten the status and point to the roadmap` |
| R9 | applied | `docs(claude): point to the roadmap for step status` |
| R10, R11, R12 | applied | `docs(architecture): describe what exists today` |
| R13 | applied | `docs(spec): note what decisions settled since the spec` |
| R14 | applied. Manual checklists get "Manual checklist of Step N, filled by the owner" instead of "kept as history" | `docs: mark step working files as history` |
| R8, R15 | applied | `docs: add a docs index and link it from the readme` |
| R16, R17 | applied | `docs(native): mark superseded now playing statements` |
| R18 | applied | `docs(shell): mark replaced answers` |
| R19 | **blocked**: the probe addon has no way to fail (`addons/probe/src/lib.rs`: one button per host call, no trap), so the planned quarantine check cannot be written as a real procedure. Crash-guard quarantine through the shell is covered by native check 19 | none |
| D1 to D18 | see "D items" below | |

Phase D checks on the result:

| Check | Before | After |
|---|---|---|
| Relative links, broken | 0 of 131 | 0 of 206 |
| Dangling references to open questions (H1 to H3) | 3 | 0 |
| "Verified" in README, CLAUDE.md, ROADMAP, ARCHITECTURE | 9 | 0 |
| Step 7 status stated (ROADMAP, README, CLAUDE.md, ARCHITECTURE, index) | 0 of 5 | 5 of 5 |
| `docs/DECISIONS.md` lines changed | | 0 |
| Files changed outside Markdown | | 0 |
| Em or en dashes added | | 0 |
| `TODO`, `TBD`, `FIXME` added | | 0 (two lines of this report name them) |
| "Vorssaint" added | | only in this report (sections 0 and 2i) and links to the reference notes |

Still open after R: everything in D, the findings in categories c and d, and
section 8. Content moved or removed: none; every change rewords or adds.

### D items (owner: "fais les D", 2026-11-29)

Applied on branch `docs/cleanup-audit`. `docs/DECISIONS.md` is edited with its
own maintenance rule (`docs/DECISIONS.md:9-15`: once the owner confirms, the
old text is deleted and the new one written), which differs from the brief's
"only a status line may be added". The brief was written for numbered ADRs,
which this file does not have.

| Item | Status | Commit |
|---|---|---|
| D1, D7 heading | applied. W15 was left out of the decided list: it has no answer | `docs(decisions): record the step 4 answers` |
| D2 | applied, except S6 (focus, waits on manual checks), `system.metrics` (open question) and the macOS `platforms.toml` entry (waits on manual checks) | `docs(decisions): record the step 5 answers` |
| D3 | applied; open question "Native addon contract" removed | `docs(decisions): record the native addon contract` |
| D4 | applied; open question renamed "Addon update" | `docs(decisions): record the addon removal rule` |
| D5 | applied, checked against `crates/pandore-core/src/shell.rs:671-682` | `docs(decisions): update the rule for native addons without a runtime` |
| D6, D7 | applied | `docs(decisions): align dated and summary lines with the current state` |
| D8 | applied: 6 new open-question sections, 3 extended | `docs(decisions): add the open questions left in working files` |
| D18 | applied | `docs(decisions): state the cost of the now playing exception` |
| D17 | applied | `docs(claude): cite the decisions that allow the shell and native code` |
| D14 | applied | `docs(spec): do not call the wasm tier a sandbox` |
| D15 | applied: open markers, `api` examples, `entry`, provider `os`, section 7 native and quarantine rules, native confirmation fields, a note on code states. Limits, colors and events stay in DECISIONS.md | `docs(spec): align open points with the recorded decisions` |
| Follow-up | references to the renamed headings in ROADMAP and ARCHITECTURE; status lines in working files | `docs: follow the recorded decisions in roadmap and architecture`, `docs: mark findings edits as recorded in decisions`, `docs(decisions): keep the spike note under first spike code` |
| D9 | applied after the owner's answer (2026-11-29: yes for Steps 3, 4 and 5). Step 5 stays "awaiting manual verification"; Step 6 stays "awaiting review" | `docs(roadmap): mark steps 3 and 4 and the step 5 findings as reviewed` |
| D10 | applied: `spikes/first-spike/` deleted (26 files), `docs/spikes/` kept | `chore(spikes): delete the first spike after the step 3 review` |
| D11, D12, D13, D16 | **not applied**, as recommended (code comments and the build point to these paths; answered questions stay as history) | |

Checks after D: 220 relative links, 0 broken; 0 files changed outside Markdown;
0 em or en dashes added. Lines removed from `docs/DECISIONS.md`: 34, all
replaced in the same change (see `git diff origin/dev -- docs/DECISIONS.md`).
No decision was added that is not in a working file as validated by the owner.

The stale untracked copy of this report in the old local checkout
(`/home/user/pandore/docs/CLEANUP-REPORT.md`) was deleted on the owner's request.
