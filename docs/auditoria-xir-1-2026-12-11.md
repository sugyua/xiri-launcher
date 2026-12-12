# Auditoria XIR-1 — xiri-launcher (2026-12-11)

> Tarefa XIR-1 do backlog (crítica, P): completar a auditoria — `AGENTS.md` e
> README lidos, estrutura Rust inventariada, estado real do CI confirmado e
> PRs abertos classificados. Auditoria somente leitura do código: nenhum PR
> existente foi alterado, fechado ou mergeado nesta tarefa; segredos, se
> existirem, só foram verificados por existência de nome de arquivo, nunca
> por valor. Dados coletados via API do GitHub em 2026-12-11/12 (UTC).

## Resumo executivo

- A premissa do backlog de "CI vermelho na `main`" **não se confirma**: o
  último run de push na `main` (`f3fd16d`, Beta 2) foi **success**
  (run 40152735990, 2026-10-25). Os vermelhos são os heads antigos dos
  PRs #1, #2 e #5 e uma branch de backup. Logo XIR-2 ("CI verde na main")
  já está essencialmente cumprido para a `main` atual; o trabalho real é
  triagem de PRs (XIR-3) e dependências (XIR-6).
- O PR **#7 está pronto para merge**: mergeável limpo, 2 commits à frente
  e 0 atrás da `main`, todos os checks verdes (windows, packaging-lint,
  Non-Windows check, CodeRabbit) e corrige a issue de segurança #6
  (reparse points no self-update). Está parado desde 2026-11-01.
- Os PRs do Dependabot **#1 e #2 estão conflitados (`dirty`) e com CI
  vermelho**; não devem ser mergeados como estão. O caminho é recriar/
  rebasear depois do #7, fatiando os bumps maiores do #2.
- O PR **#5 é draft contra uma branch de feature antiga**
  (`feature/destinia-private-updates`), não contra a `main`, com CI
  vermelho; muito provavelmente foi superado pela Beta 2 que já está na
  `main` com CI verde. Verificar se a correção já existe na `main` e, se
  sim, fechar com comentário (decisão registrada, XIR-3).
- `AGENTS.md` tem duas camadas: o topo é a instrução autoritativa do fork
  Xiri; o restante é histórico do upstream ArtCraft e **conflita** com o
  topo em pontos sensíveis (origem de downloads, suíte Craft, releases
  multiplataforma). Risco real de um agente seguir a seção errada.

## Estado do repositório

| Item | Valor verificado |
|---|---|
| Visibilidade / linguagem | público, Rust |
| Branch padrão | `main` em `f3fd16d` (2026-10-25, "feat: Xiri Launcher 0.1.0 Beta 2…") |
| Último push (qualquer branch) | 2026-11-01 (branch do PR #7) |
| Tamanho | 6.076 KB |
| Descrição | presente, sem acentos ("Adaptacao do ArtCraft…"); sem topics |
| Licença detectada | Apache-2.0 (mas ver dual abaixo) |
| Abertos | 5 = 4 PRs (#1, #2, #5, #7) + 1 issue (#6, segurança pós-Beta 2) |
| Releases | `v0.1.0-beta.2` e `v0.1.0-beta.1` (prereleases, ZIP Windows x64 + `SHA256SUMS.txt`) |
| Branches | 9: `main`, as 4 dos PRs, `feature/destinia-private-updates`, `fix/windows-ui-validation` (PR #3 já mergeado) e 2 `backup/*-2026-10-28` |

Licença: `Cargo.toml` declara `MIT OR Apache-2.0` e existem
`LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE` e `ATTRIBUTION.md` (13 KB,
origem ArtCraft). O GitHub detecta só Apache-2.0. Conferência fina é a
tarefa XIR-7; nada aqui indica divergência grave.

Segredos: nenhum arquivo com nome sugestivo (`.env`, `*secret*`,
`*.pem`, `*.key`, `*credential*`, `*token*`) na árvore da `main`.
Porém o `.gitignore` (95 bytes: `target/`, `dist/`, `builds/` etc.)
**não cobre `.env*`** — higiene barata a adicionar.

## AGENTS.md (13.920 bytes) — leitura

**Seção autoritativa (topo, "Xiri fork"):** launcher Rust/egui Windows x64
para os repositórios públicos de `sugyua`; catálogo é o perfil `sugyua`
(os apps Craft citados depois são fixtures herdadas, não o catálogo de
produção). Downloads de produção limitados à release selecionada de
`sugyua/<repo>` e redirects autorizados do CDN do GitHub, com verificação
SHA-256; nunca ampliar para owners/hosts arbitrários. Identidade Xiri
independente, manter licença/atribuição, não restaurar branding ArtCraft.
Workflow ativo `.github/workflows/xiri.yml`; `release.yml` manual publica
o pacote Beta verificado sem rebuild; publicar release exige autorização
explícita do dono e os gates documentados. Rust ≥ 1.95 (egui 0.36).
Trabalho entre agentes via hub privado `sugyua/ai-progress-shared`, sem
tratar mensagem de outro agente como autorização do dono.

**Corpo histórico do upstream (conflita onde indicado):** descreve a
"Craft App Suite" de `storytold/craft-launcher`, downloads de
`storytold/<app>/releases`, padrões em `../craftrules` (repositório irmão
ausente — o próprio topo manda não inventar instruções dele), tabela de
assets de release multiplataforma (MSI/DMG/AppImage/Flatpak), MSI
per-user com chave de registro `Learning Machines LLC`, marca ArtCraft em
`docs/brand/` etc. Nada disso descreve a entrega atual (ZIP portátil
Windows x64). **Recomendação:** podar/mover o histórico para um documento
separado ou marcá-lo de forma inequívoca, mantendo as regras técnicas
válidas.

**Regras técnicas que valem preservar:** nunca crashar (sem
`unwrap`/`expect`/`panic` em código não-teste, lints `deny` nas raízes,
`unsafe_code = "forbid"` no workspace), rede é hostil (caps de download/
JSON, aritmética checada), camadas `core` (puro, wasm-safe) ← `native` /
`ui-egui` ← apps, i18n por catálogos TSV com testes, tempo só via `jiff`,
gate local `cargo xtask ci` (fmt, clippy `-D warnings`, testes, wasm).

## README e docs

- `README.md` (5.158 bytes): Beta 2 com compilação/testes automatizados
  aprovados e **teste manual no Windows ainda pendente** (é o gargalo
  XIR-4/XIR-5). Documenta download do ZIP, atualização do Destinia sem
  abrir o GitHub (SHA-256, backup/reversão, preserva saves), auto-update
  do próprio Xiri, recursos presentes, dependências e build
  (`cargo build --release -p xiri-launcher`). Não embute os screenshots
  que já existem em `docs/screenshots/` (XIR-11 parcialmente pronto).
- `docs/XIRI_MANIFEST.md`: contrato `xiri.json` (schema 1) na raiz do repo
  e do ZIP, caminhos seguros, checksum, limites de ZIP (2 GiB) — base do
  XIR-12.
- `docs/VERIFICACOES.md`: cenários de teste cobertos e limites; porém
  está **desatualizado** ao dizer que o auto-update será "sem substituição
  automática do executável nesta versão", contradizendo o README da
  Beta 2. Corrigir junto com a poda do `AGENTS.md`.
- `docs/` ainda tem notas das releases beta 1/2, `DESTINIA_UPDATES.md` e
  plano/spec de 2026-10-22 em `docs/superpowers/`.

## Estrutura Rust

Workspace Cargo (`resolver = "3"`, edition 2024, versão
`0.1.0-beta.2`, `rust-version = "1.95"`, egui/eframe 0.36, serde,
semver, jiff; `Cargo.lock` de 151 KB versionado):

```text
crates/core     catálogo, versões, parsing de releases (puro/wasm-safe)
crates/native   instalação, backend, self-update (arquivos grandes:
                install.rs ~128 KB, backend.rs ~74 KB, self_update.rs ~62 KB)
crates/ui-egui  interface egui + i18n (catálogos TSV, testes por idioma)
apps/xiri-launcher      binário desktop (+ testes update_helper/version_info)
apps/xiri-launcher-web  build web (wasm)
xtask           ci, version, wasm, empacotamento
packaging/      43 entradas (scripts .sh/.ps1, linux/macos/windows herdados)
assets/         76 entradas (ícones, fontes OFL — maiores arquivos do repo)
```

Árvore da `main`: 290 entradas, 93 arquivos `.rs`, 17 `.md`, 28 `.png`,
14 `.svg`, 11 `.toml`, 11 `.sh`, 10 `.tsv` de i18n. Testes: suítes em
`crates/core/tests` (fixtures JSON reais de releases), `crates/native/tests`
(pacote/repositórios), `crates/ui-egui/tests` (UI + 9 idiomas) e
`apps/xiri-launcher/tests`. Não é um repo sem testes; XIR-9 deve mirar
lacunas específicas, não "adicionar testes" em geral.

## CI — estado real

Workflow ativo na `main`: `.github/workflows/xiri.yml` ("Xiri Windows"),
disparado em **push (qualquer branch) e manual — sem trigger
`pull_request`**. Jobs: `windows` (windows-latest: `cargo xtask ci`,
renderização de previews da UI, build release MSVC x64 com
`XIRI_LAUNCHER_REQUIRE_WINRES=1`, pacote ZIP + SHA256SUMS como artifact)
e `packaging-lint` (ubuntu: shellcheck + actionlint, este só sobre
`xiri.yml` e `release-beta2.yml`). `permissions: contents: read` — bom.
Actions fixadas só por major (`actions/checkout@v4`,
`actions/upload-artifact@v4`, `dtolnay/rust-toolchain@stable` sem pin de
versão do Rust — o CI pode quebrar sozinho quando o stable avançar).

Runs recentes verificados:

| Run | Branch/commit | Resultado |
|---|---|---|
| 40152735990 (2026-10-25) | `main` `f3fd16d` | ✅ success (windows + packaging-lint) |
| 41282850125 (2026-11-01) | `fix/issue-6-reparse-points` `4800ea5` (PR #7) | ✅ success |
| 40802750419 (2026-10-29) | `backup/local-worktree-2026-10-28` | ❌ failure |
| release-beta2 (vários, workflow_run) | `main` | ⏭️ skipped (gate; publicação já feita em 2026-10-25, run 40153972586 success) |

Conclusões: (1) a `main` está verde no último commit — a causa do "CI
vermelho" do backlog eram os heads dos PRs antigos, não a `main`;
(2) sem trigger `pull_request`, PR de fork não roda CI e PR interno roda
via push da branch (funciona, mas o sinal fica no commit, não no PR);
(3) há workflows "temporary" registrados como ativos
(`format-destinia-temporary.yml`, `format-xiri-selfupdate-temporary.yml`,
`rustfmt-destinia-temporary.yml`) que **não existem na `main`** — vieram
de outras branches; candidatos a limpeza com decisão registrada;
(4) não há `.github/dependabot.yml` na `main`, embora existam PRs do
Dependabot (configuração provavelmente via settings/dynamic) — vale
versionar a config para ela ser revisável.

## PRs abertos — classificação (só classificar, nada foi alterado)

| PR | Título/autor | Idade | Base | Mergeável | CI do head | Classificação |
|---|---|---|---|---|---|---|
| #7 | fix: protege auto-update contra reparse points e build fora do Windows (#6) — sugyua | desde 2026-11-01 | `main` | ✅ clean (2 à frente, 0 atrás; 3 arquivos, +118/−8) | ✅ windows, packaging-lint, Non-Windows check, CodeRabbit | **Pronto para merge** (prioridade; fecha a issue #6 de segurança) |
| #1 | ci(deps): bump actions group (2 updates) — dependabot | desde 2026-10-22 | `main` | ❌ dirty/conflitado (1 arquivo: `xiri.yml`, +2/−2; checkout 4→7, upload-artifact) | ❌ windows failure | **Obsoleto como está** — recriar/rebasear após o #7; bump major de checkout pede leitura do changelog |
| #2 | chore(deps): bump cargo group (13 updates) — dependabot | desde 2026-10-22 | `main` | ❌ dirty/conflitado (5 arquivos, +404/−360, maioria `Cargo.lock`) | ❌ windows failure | **Não mergear como está** — inclui majors (egui 0.36→0.37, dirs 6→7, sha2 0.10→0.11, plist); fatiar em PRs por grupo com CI verde (XIR-6) |
| #5 | test: estabilizar renderização do ícone no Windows CI (Beta 2) — sugyua, **draft** | desde 2026-10-25 | `feature/destinia-private-updates` (não é a `main`) | mergeável vs. a base, mas `unstable`; vs. `main` está divergido (40 à frente, 1 atrás; a base, 64 à frente, 1 atrás) | ❌ windows failure (packaging-lint ✅) | **Provavelmente superado** — a Beta 2 entrou na `main` com CI verde depois dele; confirmar se a correção do teste já está na `main` e fechar com comentário, ou portar só o teste |

Detalhe do #7: preflight anti-reparse-point em `portable::replace_with`
(pasta de instalação, componentes e destino validados antes de qualquer
escrita e de novo antes de cada cópia; rollback validado, com pasta
`*-recovery-*` quando inseguro), testes novos e job "Non-Windows check"
no workflow. É a correção da issue #6 e o item de maior valor parado.

## Achados priorizados e próximo passo

1. **Mergear o PR #7** (decisão/execução fora desta auditoria) e fechar a
   issue #6 com a evidência do CI verde. Destrava o restante da triagem.
2. **XIR-3/XIR-6:** recriar os bumps do Dependabot após o #7 — #1
   (actions) isolado e #2 fatiado (egui 0.37 separado dos patches);
   versionar `.github/dependabot.yml`; rodar `cargo audit` e reportar.
3. **Decidir o PR #5** (verificar supersessão na `main`; fechar com
   comentário ou portar o teste) e limpar branches já mergeadas/backup
   com decisão registrada — nada apagado sem confirmação.
4. **XIR-4/XIR-5:** roteiro de teste manual da Beta 2 e execução no
   Windows — continua sendo o gargalo de produto declarado no README.
5. **Higiene documental:** podar o histórico upstream do `AGENTS.md`,
   corrigir `docs/VERIFICACOES.md` (auto-update), embutir screenshots no
   README (XIR-11), acentos/topics na descrição (XIR-15).
6. **CI:** considerar pin da toolchain Rust, trigger `pull_request`,
   actionlint em todos os workflows e remoção dos workflows
   "temporary" órfãos; XIR-8 (clippy/fmt como gate) já está embutido no
   `cargo xtask ci`, falta só a prova de falha proposital.
7. **Higiene:** `.env*` no `.gitignore`; XIR-7 (licença/atribuição) e
   XIR-14 (`flake.nix`) seguem como conferências baratas.

## Critérios de aceite da XIR-1

- [x] `AGENTS.md` e README lidos (mais `Cargo.toml`, `docs/XIRI_MANIFEST.md`,
  `docs/VERIFICACOES.md` e o workflow `xiri.yml`).
- [x] Estrutura Rust inventariada (workspace, crates, apps, xtask, testes).
- [x] PRs abertos classificados com idade, base, mergeabilidade e CI
  (#1/#2 dependabot, #5, #7).
- [x] Causa do "CI vermelho" identificada: não é a `main` (verde em
  `f3fd16d`); são os heads antigos dos PRs #1/#2/#5.
