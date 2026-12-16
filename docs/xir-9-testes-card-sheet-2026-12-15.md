# XIR-9 fatia 7 — testes de `card_parts.rs` e `sheet.rs` (ui-egui) — 2026-12-15

`crates/ui-egui/src/card_parts.rs` e `crates/ui-egui/src/sheet.rs` tinham 0
testes. Esta fatia adiciona 8 testes unitários (4 em cada arquivo), sem mudar
código de produção:

- **`strip_version`**: o salto "0.4.0 → 0.5.0" só aparece com atualização
  esperando e as duas versões conhecidas; nos outros status mostra a instalada.
  Sem a última versão (consulta ainda sem resposta) mostra só a instalada; sem
  instalada, só a última; instalada sem versão legível conta como sem versão;
  tag que não é versão aparece como a própria tag. Sem nenhuma versão
  conhecida, a faixa fica vazia em qualquer status.
- **`last_updated`**: só existe com release encontrada e datada — sem consulta,
  sem release, com falha de consulta ou sem data, é `None`. Com data, o texto
  traz o ano (a redação é traduzida, então só o ano é afirmado).
- **`sheet::size`**: janela grande para no máximo do diálogo; janela menor
  perde 64 de largura e 48 de altura; janela exatamente nas margens ou abaixo
  delas ainda dá tamanho positivo (1×1), nunca zero ou negativo; o máximo
  limita por eixo.
- **`sheet::frame`**: superfície da página, regra forte de 1 px, margem
  interna zero (o cabeçalho vai até as bordas) e a sombra do tema, nos dois
  temas.
- **`sheet::columns`**: largo, duas metades iguais separadas pelo vão, na
  mesma linha; estreito, empilhadas em largura total, a segunda abaixo da
  primeira.
- **`sheet::accent_scroll`**: barra de 10 px na cor dada (inativa a 80%,
  hover/ativa cheia), fundo tingido e os visuais da página devolvidos intactos
  para o conteúdo da área de rolagem.

Limites: `blurb` (quebra de texto do egui), `hero`/`panel` (desenho) e os
arquivos `bar.rs`/`xiri_details.rs` ficam para fatias seguintes. `size` com
máximo menor que 1 entraria em pânico no `clamp`; nenhum chamador faz isso
(todos passam tamanhos de diálogo reais), então fica registrado sem correção
nesta fatia de testes.
