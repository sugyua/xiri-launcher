# XIR-8 — Clippy/fmt como gate de CI (2026-12-15)

Aceite do backlog: PR com violação proposital falha; `main` passa. Cumprido e
provado nos runs do PR #17.

## Lacuna encontrada

- `.github/workflows/xiri.yml` disparava só em `push` (qualquer branch) e
  `workflow_dispatch`. Sem gatilho `pull_request`, um PR de fork/externo não
  tinha gate nenhum, e o sinal no PR dependia do push da branch no próprio
  repositório.
- `cargo fmt --check` e `cargo clippy -D warnings` já existiam, mas só dentro
  do job Windows pesado (`cargo xtask ci`: fmt + clippy + testes + wasm,
  ~20 min). Sinal de lint demorava o job inteiro e só existia no Windows —
  código `cfg(not(windows))` nunca passava pelo clippy.

## Mudança (só `.github/workflows/xiri.yml`)

- Gatilhos: `push` restrito a `main`, novo `pull_request`, mantém
  `workflow_dispatch`. O `push` na `main` preserva o `release-beta2.yml`,
  que exige `workflow_run` de push na main com sucesso.
- Novo job `lint` (`fmt + clippy`, Ubuntu): `cargo fmt --all -- --check` e
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, com as
  mesmas dependências de sistema do job Non-Windows. O passo do clippy usa
  `if: ${{ !cancelled() }}` para reportar mesmo quando o fmt já falhou.
- O job Windows continua rodando `cargo xtask ci` completo como segunda
  camada (testes + wasm + clippy no alvo Windows).

Efeito colateral aceito: push em branch sem PR não dispara mais o workflow;
o caminho de verificação passa a ser abrir o PR (inclusive dependabot).

## Prova

1. Código limpo (commit `8550be6`): job `fmt + clippy` **success** — a
   `main` atual passa no gate novo, inclusive clippy de workspace inteiro
   no Linux.
2. Violação proposital temporária em `xtask/src/main.rs` (função mal
   formatada com `value + 0`, commit `54848aa`): job `fmt + clippy`
   **failure**, com os passos `rustfmt` e `clippy` ambos reprovando
   (run 49619863105). Violação removida no commit seguinte (`7c62bc4`),
   restaurando o arquivo original byte a byte.

## Limites

- O gate novo não roda testes nem wasm; isso segue no job Windows.
- Clippy no Linux cobre o código não-Windows; o clippy do `xtask ci` no
  Windows cobre o restante. Nenhum dos dois usa `--all-features` (o
  workspace não declara features próprias relevantes hoje).
