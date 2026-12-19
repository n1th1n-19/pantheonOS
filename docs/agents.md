# Working on PantheonOS with Claude Code

PantheonOS is set up so anyone can customise it with Claude Code on a laptop.

## What the repo gives the agent

- [CLAUDE.md](../CLAUDE.md): the rules, above all asking before anything writes to a phone.
- `.claude/skills/pantheon-backup`: walks a user through backing up any phone with Isis.
- `.claude/skills/pantheon-port`: starts a new phone's `devices/<codename>/` folder using read-only
  commands only.
- `.claude/hooks/block-dangerous-git.sh` (from the git-guardrails skill, narrowed): blocks force
  pushes, pushes to `main`, `reset --hard`, `clean -f`, `branch -D` and `checkout .`/`restore .`.
  Feature-branch pushes and tags work. Tests: `tests/hooks/guardrails.bats`.
- Device files and docs that say what each phone needs, so the agent never has to guess.

## Recommended skills

Install the ones you want with `npx skills add <package> -g -y`. Each has been checked for install
count or an official publisher.

| Stage | Skill | Package |
|---|---|---|
| Planning and test-first work | superpowers (brainstorming, writing-plans, executing-plans, test-driven-development, systematic-debugging) | Claude Code plugin `superpowers` |
| Writing without filler | antislop | `npx antislop-ai` |
| Agent instructions | writing-for-agents | `mattpocock/skills@writing-for-agents` |
| Design docs | doc-coauthoring | `anthropics/skills@doc-coauthoring` |
| Git and versions | git-workflow-and-versioning | `addyosmani/agent-skills@git-workflow-and-versioning` |
| Git safety | git-guardrails-claude-code | `mattpocock/skills@git-guardrails-claude-code` |
| Changelogs | writing-changelogs | `riekelt/technical-writer@writing-changelogs` |
| CI | github-actions, github-actions-hardening | `callstackincubator/agent-skills@github-actions`, `github/awesome-copilot@github-actions-hardening` |
| Shell | bash-defensive-patterns, bats-testing-patterns | `wshobson/agents@bash-defensive-patterns`, `wshobson/agents@bats-testing-patterns` |
| Kernel | linux-kernel-architecture, linux-kernel-modules, device-tree, linux-kernel-oops | `mohitmishra786/low-level-dev-skills@...`, `intel/linux-kernel-oops@linux-kernel-oops` |
| Android trees | android-build | `hyperb1iss/hyperdroid-skill@android-build` |
| Services | systemd-services, linux-hardening | `bagelhole/devops-security-agent-skills@...` |
| Rust | rust-best-practices | `apollographql/skills@rust-best-practices` |
| UI | slint | `slint-ui/ai-plugins@slint` |
| Models | llama-cpp, Hugging Face skills | `magnus919/agent-skills@llama-cpp`, Claude Code plugin `huggingface-skills` |
| Security | threat-model | `anthropics/claude-plugins-official@threat-model` |

## Prompts that work

- "Read CLAUDE.md and docs/roadmap.md, then tell me what phase 1 needs on my phone."
- "Use the pantheon-port skill for my Galaxy A13; only run read-only commands."
- "Back up my phone with Isis; show me the dry run first."
