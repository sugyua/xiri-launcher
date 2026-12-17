# XIR-9 fatia 27 — testes de `widgets.rs` (2026-12-16)

`crates/ui-egui/src/widgets.rs` tinha 0 testes. Esta fatia adiciona 11 testes
(só testes, sem código de produção):

- `human_bytes`: fronteiras KB/MB/GB, incluindo 1 byte abaixo de 1 MiB/1 GiB
  (lê "1024 KB"/"1024 MB") e o piso de "1 KB".
- `tone_color`: os 5 tons nos temas escuro e claro.
- `cells`: clique muda e reporta uma vez, clicar no escolhido não reporta,
  contagem entra no nome anunciado, caixa compartilhada sem vão e ordem de
  leitura preservada em pai right-to-left.
- `cells_apart`: o vão pedido aparece entre as opções.
- `button`: largura mínima honrada, altura `CONTROL_H`, desabilitado não
  reporta clique. `button_width`: mínimo nunca é violado e rótulo maior pede
  mais largura.
- `nav_icon`: quadrado do tamanho pedido; ocupado (spinner) ignora clique.
- `glyph_button`: quadrado `CONTROL_H` nos dois glifos, clique reportado.
- `badge`/`tag`: altura fixa do badge (20) e largura crescendo com o texto;
  tag com respiro em volta do rótulo.
- `hud_elided`: corta na largura dada mantendo o nome completo acessível.
- `progress`: legenda anunciada com fração parcial, acima de 1 e indeterminada.
- `icon_links`: ordem de leitura preservada em pai right-to-left; serviço
  desconhecido não desenha nada.

Limites: desenho em si (cores de hover, spinner, barra de progresso) não é
afirmado pixel a pixel; `window_buttons`/`window_edges`/`title_bar_drag`,
`more_menu`, `wordmark` e `hud_link` (abrem URL/janela) ficam para fatia
posterior.
