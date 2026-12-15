# XIR-9 (fatia 1) — testes da crate core: módulo `xiri`

Data: 2026-12-15. Tarefa do backlog XIR-9 (testes das crates centrais, 1 PR por crate,
contagem antes/depois). Esta fatia cobre a crate `xiri-launcher-core`, começando pelo
módulo sem nenhum teste unitário: `crates/core/src/xiri.rs` (contrato do manifesto
`xiri.json`, catálogo de repositórios do dono e URLs de download confiáveis).

## Contagem

| | Antes | Depois |
| --- | ---: | ---: |
| Testes unitários da crate core | 42 (41 passam, 1 ignorado) | 54 (53 passam, 1 ignorado) |
| Testes de integração (`crates/core/tests/`) | 4 | 4 |
| Testes unitários em `xiri.rs` | 0 | 12 |

Comando: `cargo test -p xiri-launcher-core` (53 + 4 verdes), mais
`cargo clippy --all-targets -- -D warnings` e `cargo fmt --all -- --check` limpos.
A prova foi local numa cópia da crate core (mesmas dependências e `clippy.toml` do
repositório); o CI do PR roda a suíte completa do workspace.

## O que os 12 testes novos cobrem

- `AppInfo::trusted`: só o repositório do dono (`sugyua/<id>`) é confiável, sem
  importar a caixa do dono/repo; id com `../`, `/` ou vazio nunca é confiável.
- URLs derivadas (`repo_url`, `releases_url`, `website`) e `stems`.
- Conversão `CraftApp -> AppInfo`: identidade preservada, `default_branch = "main"`,
  sem manifesto; o launcher é confiável e os apps da suíte (outro dono) não são.
- `parse_manifest`: padrões (visível, categoria `program`, sem pacote Windows),
  jogo oculto com ícone e entrada `.EXE` maiúscula, rejeição de manifesto acima de
  64 KiB, JSON inválido, `schema_version` ausente/0 e enums desconhecidos.
- Ícone do manifesto: precisa ser PNG relativo com extensão `.png` minúscula
  (a checagem é sensível a caixa de propósito, pois o caminho é buscado como escrito).
- Pacote Windows: asset precisa ser um `.zip` sem pasta; tipo de entrada precisa
  casar com a extensão (`.exe` × `.ps1`, caixa ignorada); caminho reservado
  (`CON.exe`) é rejeitado.
- `valid_entry_path`: nomes reservados do Windows (`COM1`, `LPT9`), caracteres de
  controle e `<>|?*"`, ponto/espaço no fim e o limite de 240 caracteres; nomes que
  só começam parecido (`COM10`, `console`, `contact.txt`) e `.hidden/` passam.
- `catalog`: ordenação sem caixa, deduplicação por repositório sem caixa, filtro de
  privado, `full_name` divergente e nomes inválidos (`..`, `bad:name`), propagação
  de descrição e branch padrão.
- `package_asset`: exige manifesto com pacote Windows, `SHA256SUMS.txt` com essa
  caixa exata, asset presente e nenhum erro de manifesto registrado.
- `trusted_download_url`: hosts CDN do GitHub aceitos; espaço, barra invertida,
  URL acima de 16 KiB e hosts parecidos (`github.com@evil.test`,
  `github.com.evil.test`) rejeitados.

Nenhum código de produção mudou: o diff em `xiri.rs` é só o módulo de testes.

## Prova de que os testes pegam regressão

Mutação temporária em `trusted()` (retornar sempre verdadeiro) fez 2 dos testes
novos falharem (`trusted_only_for_the_owners_repo_matching_the_id` e
`craft_app_conversion_keeps_identity_and_starts_without_a_manifest`); revertida,
a suíte voltou a verde.

## Próximas fatias da XIR-9

- `crates/native`: lógica pura ainda sem teste direto (ex.: `manifest.rs`,
  `xiri_repositories.rs` já tem integração; `paths.rs`/`packages.rs` a mapear).
- `crates/ui-egui`: já tem suíte grande de i18n/UI; mapear módulos puros
  (`model.rs`, `local_time.rs`) antes de escrever.
- `apps/xiri-launcher`: `settings_file.rs`/`spaces.rs` são candidatos de config.
