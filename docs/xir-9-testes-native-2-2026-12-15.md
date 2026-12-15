# XIR-9 (fatia 4) — testes da crate native: `login.rs`, `source.rs` e padrões do `manifest.rs`

Data: 2026-12-15. Tarefa do backlog XIR-9 (testes das crates centrais, 1 PR por
crate, contagem antes/depois). Esta fatia cobre a crate
`xiri-launcher-native` pelos módulos que a fatia 2 deixou mapeados:
`login.rs` e `source.rs` (0 testes unitários) e os padrões de serialização
antigos do `manifest.rs` (1 teste).

## Contagem

Contagem de atributos `#[test]` no código da crate:

| | Antes | Depois |
| --- | ---: | ---: |
| `crates/native/src/source.rs` | 0 | 7 |
| `crates/native/src/login.rs` | 0 | 4 |
| `crates/native/src/manifest.rs` | 1 | 4 |
| Crate native inteira | 226 | 240 |

Parte dos testes do `login.rs` é `#[cfg(...)]` por plataforma (remoção fora
do Windows, caminho XDG no Linux/FreeBSD, escape XML no macOS), então nem
todos rodam em cada job; os de `source.rs`/`manifest.rs` rodam em qualquer
plataforma, sem rede.

## O que os testes novos cobrem

- `source.rs` (cache de releases do GitHub): cache vazio é miss; uma
  resposta buscada sem prereleases não serve a uma checagem com prereleases
  (e vice-versa); "repo sem releases" é uma resposta (`LatestRelease::None`),
  não um miss; guardar de novo substitui a entrada do repo; `save()` +
  recarregar preserva entradas e ETags; arquivo de cache lixo ou parcial
  (formato antigo, campos faltando) começa vazio em vez de meio-carregar; a
  janela de rate-limit só conta enquanto está no futuro; com rate-limit
  ativo, `latest()` de prereleases responde do cache sem tocar a rede —
  falha nomeada sem cache, `Found` com cache.
- `login.rs` (iniciar com o sistema): a identidade
  `io.github.sugyua.xiri-launcher` e a flag `--hidden` são estáveis (renomear
  orfanaria a entrada registrada por versões anteriores); remover uma
  entrada inexistente é sucesso e uma existente some; a entrada XDG mora em
  `autostart/io.github.sugyua.xiri-launcher.desktop`; o escape XML do plist
  cobre `&`, `<` e `>`.
- `manifest.rs`: registro antigo sem `files`/`needs_root` ganha os padrões
  (`[]`/`false`); manifesto com kind desconhecido ou sem o campo `apps`
  carrega como vazio; `save()` cria a pasta pai e preserva todos os apps,
  ordenados pelo nome.

Nenhum código de produção mudou: o diff final é só os módulos de teste e
este relatório.

## Prova de que os testes pegam regressão

Mutação temporária em `source.rs` (remover o filtro de prereleases do
cache, `.filter(|e| e.prereleases == prereleases)` → `.filter(|_| true)`)
foi commitada na branch do PR só para o CI mostrar os testes novos
falhando (run 49677537787, job windows vermelho), e revertida em seguida,
antes do merge. Com a mutação, uma resposta estável passava a servir a
checagem de prereleases: são os testes de filtro por prereleases e de
"sem releases" que reprovam esse comportamento.

## Próximas fatias da XIR-9

- `crates/native`: `xiri_package.rs` (só Windows) e os módulos grandes já
  cobertos (`install.rs`, `self_update.rs`, `http.rs`) têm suítes próprias.
- `crates/ui-egui`: `motion.rs`/`notes.rs` (2–6 testes hoje).
- `apps/xiri-launcher`: `settings_file.rs`/`spaces.rs` são candidatos de
  config.
