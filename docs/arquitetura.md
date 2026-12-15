# Arquitetura do Xiri Launcher

Documento conferido contra o código da `main` em 2026-12-15 (XIR-10).
Ele descreve onde cada responsabilidade mora; não é roteiro de uso
(para isso, veja o [README](../README.md) e [teste-beta.md](teste-beta.md)).

## Visão geral

O repositório é um workspace Cargo (resolver 3, edição 2024, Rust ≥ 1.95,
versão única em `[workspace.package]`) com membros `crates/*`, `apps/*` e
`xtask`. A regra central é a separação entre lógica pura, interface e
efeitos no sistema operacional:

```text
apps/xiri-launcher ──────┐
                         ├── crates/ui-egui ── crates/core
apps/xiri-launcher-web ──┘          ▲
                                    │ Command / Event (protocol)
apps/xiri-launcher ── crates/native ┘  (só desktop)

xtask        ferramenta do workspace (CI local, ícones, versão, espelho local)
packaging/   scripts e manifestos de empacotamento por sistema
assets/      ícones, fontes e identidade visual versionados
```

A interface nunca faz I/O: ela desenha o modelo e envia
`Command`s a um `Backend`; o backend responde com `Event`s
(`crates/core/src/protocol.rs`). É isso que permite a mesma interface
rodar no desktop e no navegador, trocando só o backend e a casca.

## `crates/` — bibliotecas

### `crates/core` (`xiri-launcher-core`)

Dados e lógica puros, sem I/O, seguros para wasm32 — é a única crate da
qual todas as outras dependem. Módulos: `catalog` (catálogo da
biblioteca de apps), `details`, `distro`, `feed`, `platform`
(sistema/arquitetura/tipo de pacote), `protocol` (contrato
`Command`/`Event`/`Backend` entre interface e backend), `release`
(parse de releases do GitHub e escolha do asset), `status` (instalado ×
última versão → estado do app), `time`, `version` e `xiri` (manifesto
`xiri.json`). Dependências só de serialização/versão/data
(`serde`, `serde_json`, `semver`, `jiff`).

### `crates/ui-egui` (`xiri-launcher-ui-egui`)

A interface egui compartilhada entre desktop e web: grade/tabela de
apps, detalhes, diálogos, configurações, temas, ícones e i18n
(`src/i18n/`, traduções em `.tsv`). Expõe `LauncherUi` e o trait `Host`
— o que só a casca sabe fazer (notificações, bandeja, sair). Depende só
de `core` (+ egui/eframe via cascas); código específico de plataforma
fica atrás de `cfg(target_arch = "wasm32")` (ex.: fuso horário do
navegador × do sistema, fonte CJK só fora do wasm). Os testes em
`tests/` usam `egui_kittest` com snapshots por idioma.

### `crates/native` (`xiri-launcher-native`)

O backend de desktop: tudo que é lento ou toca o sistema roda em
threads de trabalho e volta como `Event`, para a interface nunca
esperar. Módulos principais: `backend`/`xiri_backend` (orquestração),
`source` (origem das releases — GitHub hoje), `http` (HTTPS com
rustls e verificação de certificados do sistema), `detect` (apps
instalados), `install`/`packages`/`xiri_package` (instalar/atualizar,
pacote Windows), `manifest`, `paths`, `process`, `queue`,
`self_update`/`xiri_self_update` (atualizar o próprio Xiri),
`destinia_updates` (atualizações do Destinia), `desktop_entry`,
`login`, `proxy`, `screenshots`, `single_instance` e `feed_throttle`.
Partes só-Windows (`portable`, `xiri_package`) ficam atrás de
`cfg(windows)`. A feature `local-mirror` (só desenvolvimento) permite
apontar os downloads para um espelho local do `xtask`; builds de
release nunca a ligam.

## `apps/` — executáveis (cascas)

### `apps/xiri-launcher`

O aplicativo desktop (binário `xiri-launcher`). Liga `core` +
`ui-egui` + `native` via eframe (wgpu, Wayland/X11) e cuida do que é
do processo: `main.rs` (janela, ciclo de vida, instância única),
`tray.rs` (ícone na bandeja/menu), `logging.rs`, `settings_file.rs`
(ler/escrever as configurações sem janela), `system_theme.rs`,
`motion.rs` (reduzir animações do sistema) e `spaces.rs` (macOS).
`build.rs` embute metadados/ícone do executável.

### `apps/xiri-launcher-web`

A versão no navegador (wasm32, servida com Trunk — `Trunk.toml` +
`index.html`). Como o navegador não instala apps, ela lista a
biblioteca com a última release de cada app (lida direto da API do
GitHub) e oferece o download certo para o sistema do visitante. Usa
`core` + `ui-egui`, sem `native`. Fora do wasm32 o binário só imprime
como rodar com `trunk serve`.

## `xtask/` — ferramenta do workspace

`cargo xtask <comando>`, Rust puro (só std; chama `cargo` por
`std::process::Command`). Comandos: `ci` (fmt → clippy → testes →
wasm, para no primeiro erro), `wasm` (confere as crates seguras para
wasm32: `core` e o app web), `version [set X.Y.Z]` (versão única do
workspace em `Cargo.toml` + `Cargo.lock`), `ico`/`icns` (empacotar
PNGs em ícones Windows/macOS em qualquer sistema) e `local
sync|serve|status` (compilar os apps dos checkouts locais e servi-los
como espelho para a feature `local-mirror`).

## `packaging/` — distribuição por sistema

Scripts e manifestos, um subdiretório por alvo, consumidos pelos
workflows de release e conferidos no CI (`packaging-lint`):

| Pasta | Conteúdo |
| --- | --- |
| `packaging/windows/` | `package.ps1`, instalador WiX (`.wxs`/`.wxl`), assinatura (`sign.ps1`), identidade e ícones |
| `packaging/linux/` | `package.sh`, AppRun/AppImage, Flatpak (`flatpak/`), nfpm, `.desktop` e metainfo |
| `packaging/macos/` | `package.sh`, `Info.plist.in`, entitlements, DMG (`dmg/`), importação de certificado e verificação |
| `packaging/freebsd/` | `package.sh` |
| `packaging/web/` | `package.sh` do build web + cabeçalhos (`_headers`, `.htaccess`) |
| `packaging/` (raiz) | `env.sh` e `icons.sh` compartilhados, `.shellcheckrc` |

## O resto da raiz

- `assets/` — ícones do app (`app-icon/`, vários tamanhos + `.ico`/
  `.icns`), ícones dos apps do catálogo (`app-icons/`), fontes com
  licenças OFL (`fonts/`), ícones sociais (`social/`) e a identidade
  Xiri (`xiri/`).
- `docs/` — este documento, contrato do manifesto
  ([XIRI_MANIFEST.md](XIRI_MANIFEST.md)), atualizações do Destinia,
  notas de release, verificações, capturas e relatórios datados das
  tarefas de melhoria (`xir-*.md`).
- `.github/workflows/` — `xiri.yml` (CI: lint fmt+clippy, Windows,
  não-Windows e packaging-lint; roda em push na `main` e em PR),
  `release.yml` e `release-beta2.yml` (publicação). Dependabot em
  `.github/dependabot.yml`.
- `flake.nix`/`flake.lock` — ambiente Nix; `clippy.toml`/`rustfmt.toml`
  — estilo; `AGENTS.md`/`CLAUDE.md` — instruções para agentes;
  `LICENSE-MIT`/`LICENSE-APACHE`/`NOTICE`/`ATTRIBUTION.md` — licença
  dupla e atribuição do projeto original.

## Regras que a estrutura impõe

1. **Lógica nova vai para `core`** se não precisar de I/O; assim ela
   entra no desktop, na web e nos testes sem duplicação.
2. **`ui-egui` não conhece o sistema operacional**: precisa de algo da
   casca, pede pelo trait `Host`; precisa de dados/ação, manda
   `Command` ao backend.
3. **Efeitos (rede, disco, instaladores) só em `native`**, em threads
   de trabalho, reportando por `Event`.
4. **Versão é uma só** (`[workspace.package]`), alterada via
   `cargo xtask version set`.
5. `unsafe` é proibido no workspace (`unsafe_code = "forbid"`) e as
   crates negam `unwrap`/`expect`/`panic` fora de testes.
