# XIR-9 fatia 20 — testes de `details.rs` e `release.rs` (crate core)

Data: 2026-12-16. Tarefa do backlog XIR-9 (testes das crates centrais), fatia 20.

## Contagem

- `crates/core/src/details.rs`: 5 → 8 testes.
- `crates/core/src/release.rs`: 7 → 14 testes.

## O que passou a ser coberto

- `details`: `by_id` exato (caixa/espaços/prefixo não casam), `paragraphs` com
  espaços e linhas vazias, constantes das capturas (`SCREENSHOTS_BASE`,
  `SCREENSHOTS_REV`, `MAX_SCREENSHOT_BYTES`), plataformas por app (3 com a
  variante BSD, 10 com a padrão), total de capturas (39; PdfCraft e FigCraft
  sem captura, DesignCraft com uma), títulos de recursos e chaves de captura
  únicos por app, textos sem espaços nas bordas e a assinatura JPEG exata.
- `release`: `version_label` com e sem versão, `apply_sums` só preenchendo o
  que falta (primeira soma vence, caixa exata), `sums_asset` exato, limite de
  2.000 caracteres e todos os metacaracteres de `safe_web_link`, confinamento
  do mirror, fallbacks e truncamentos do parse (nome cortado em fronteira
  UTF-8, notas no teto), filtro campo a campo dos assets (digest em maiúsculas
  normalizado, digest inválido descartado sem perder o asset, tamanho ausente
  ou negativo vira 0), bordas de `parse_sha256sums`, `tag_from_redirect`,
  `valid_file_name` e da lista de releases (rascunho, empate fica com o
  primeiro, tag sem versão ignorada).

## Correção encontrada pelos testes

Segmentos de travessia percent-encoded (`%2e%2e`, `.%2e`, `%2e.`, `%2e`)
passavam: em `download_url_under` como tag ou nome, no mirror, e no
`html_url` da release (que também aceitava `../` literal depois de
`/releases/`). `contains_traversal` agora decodifica `%2e` antes de comparar,
`download_suffix_ok` consulta a travessia e o `html_url` exige o mesmo
confinamento dos downloads. Nomes legítimos com pontos (`a..b.zip`) seguem
aceitos.

## Limites

- `release_from_sums` continua confiando que tag e nomes já foram validados
  por quem chama (`tag_from_redirect`/`parse_sha256sums`); registrado em
  teste que uma tag de pré-release gera `prerelease: false`.
- Sem prova por mutação nesta fatia se a janela do ciclo não permitir; a
  prova é o CI do PR.
