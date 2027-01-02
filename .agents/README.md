# Repo role skills for child sessions

Reusable role prompts for child sessions are project **skills** under
`.agents/skills/bento-*`, plus the existing `.agents/skills/plugin-demo-video`
skill. OpenCode/OpenChamber auto-discovers `.agents/skills/<id>/SKILL.md` from
the repo. A lead session picks the matching role skill, tells the child to
load it with the `skill` tool (or read `.agents/skills/<id>/SKILL.md` if the
skill tool is unavailable), and adds the task brief. This file stays outside
`.agents/skills/` on purpose so it is not discovered as a skill.

The lead session always keeps: user questions/decisions and approval gates,
final proof checks, commits/pushes/tags/releases, and uploads to the user's
physical reader (unless it explicitly delegates a step). Child sessions do not
spawn further agents.

## Role skills

| Skill ID | When to use | Owned deliverable | Boundary |
|---|---|---|---|
| `bento-product-designer` | New plugin/feature design or design feedback: PRD, states/copy, 480×800 e-ink mockups | `docs/design/prd/<plugin>.md` + `docs/design/prd/mockups/<plugin>/` (or existing PRD/mockup set) | Design docs/mockups only; no plugin code or TECH-SPEC |
| `bento-tech-spec-writer` | Approved PRD/mockups need an implementation-ready technical spec, or spec-review findings need resolving | `plugins/<plugin>/docs/TECH-SPEC.md` | Spec only; no product code, PRD or mockups |
| `bento-spec-reviewer` | Independent review before implementation starts or before accepting spec fixes | `plugins/<plugin>/docs/SPEC-REVIEW.md` (append rounds) | Read-only on spec/PRD/mockups/code; writes only its report |
| `bento-implementer` | Accepted spec/fix round is ready to implement in the target plugin | Plugin code, tests, goldens, fixtures, mockups/docs updates needed by the spec, measured budgets | Edits only the scoped plugin (+ shared crate/mockups/docs only when the brief says so); no commits/reader upload unless asked; never edits `SPEC-REVIEW.md`, `REVIEW.md`, `QA-REPORT.md` |
| `bento-implementation-reviewer` | Implementer reports done; independent code/test/golden review before QA | `plugins/<plugin>/docs/REVIEW.md` (append rounds) | Read-only on product code/tests/goldens/spec/PRD/mockups; writes only its report |
| `bento-qa-emulator` | Independent live QA of a release build on eink-qemu X4 Pro | `plugins/<plugin>/docs/QA-REPORT.md` (append rounds) + curated device captures for docs/video where asked | Read-only on product code/tests/goldens; writes QA reports/captures in `build/` or final-build screenshots only when scoped; never uploads to the reader |
| `bento-docs-video` | Phase 5 final-build docs, screenshots, README/CHANGELOG and demo video | Plugin README/CHANGELOG, final-build 480×800 screenshots, demo MP4 + notes + inline GitHub attachment, minimal root docs | No product code/tests/goldens/fixtures/spec/PRD; no commit/release/reader upload |

Release/tag/asset steps stay with the lead unless it explicitly delegates
them; no separate release-role skill is kept.

## Shared rules (all role skills)

- Read `AGENTS.md`, `docs/design/DESIGN-PATTERNS.md`, and the relevant
  PRD/TECH-SPEC/README before working. Follow `docs/emulator-testing.md` for
  emulator work and `.agents/skills/plugin-demo-video/SKILL.md` for videos.
- Verify upstream/API facts from the real source (local checkout, upstream
  repo/docs, or live command output) rather than memory; state the commit or
  file:line evidence.
- Child sessions do not spawn further agents (`session.create`, `subagent`,
  workflows). Report back to the lead and let the lead decide.
- The **lead** owns user questions/decisions, phase gates, commits/pushes,
  tags/releases and uploads to the user's physical reader. Never commit, push,
  tag, open a release, or upload to the reader unless the lead/user explicitly
  asks for it in the brief.
- Never put local reader IP/LAN details, host-specific network facts,
  credentials/tokens or other secrets into docs, reports, artifacts or commits.
- Preserve unrelated dirty user changes in the working tree; never reset,
  checkout, or reformat files outside your scope.
- One owner per outcome: do not edit another role's report
  (`SPEC-REVIEW.md`, `REVIEW.md`, `QA-REPORT.md`) unless that role's brief
  says so. Review/QA roles are read-only on product code and write only their
  report.
- Use the same model/provider as the lead session (inherit; do not ask for a
  different model).
- Report back concisely: artifacts/paths changed, exact commands run and
  their proof/output, failures or blockers, deviations from the brief, and
  what remains for the lead or next role.

## How a lead composes a child prompt

Start the child prompt with an explicit skill load, then the brief:

```text
Load and follow the project skill bento-implementer with the skill tool
before doing anything. Then: <task brief>
```

If the skill tool is unavailable, say: "Read and follow
`.agents/skills/bento-implementer/SKILL.md` before doing anything." Use the
exact skill ID from the table above; do not paste another role's prompt. Pass,
as separate sections:

1. **Skill**: exact ID (`bento-product-designer`, `bento-tech-spec-writer`,
   `bento-spec-reviewer`, `bento-implementer`,
   `bento-implementation-reviewer`, `bento-qa-emulator`, `bento-docs-video`)
   and the load instruction above.
2. **Task**: the concrete goal and phase, scoped to one plugin/feature.
3. **Artifacts/paths**: PRD, mockups, TECH-SPEC, review/QA reports, target
   plugin, relevant tools/fixtures, and any cards/runs to use.
4. **Current state / known decisions**: accepted lead decisions, prior
   round findings, branch/dirty-tree notes, which gates were already run.
5. **Acceptance / proof**: exact deliverables, required checks/commands,
   what counts as done, and any deliberate holds (e.g. "do not update docs
   until QA passes").

Do not paste the repo's `AGENTS.md`, `DESIGN-PATTERNS.md`, bench commands or
prior reports in full — point to them by path and restate only the decisions
that changed. Do not duplicate a sibling role's job in the same brief; chain
roles (design → spec → spec review → implement → implementation review → QA →
docs/video → lead release) and let the lead evaluate each handoff.
