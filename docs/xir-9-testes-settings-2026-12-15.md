# XIR-9 fatia 5 — testes de `settings.rs` (ui-egui) — 2026-12-15

`crates/ui-egui/src/settings.rs` tinha 0 testes. Esta fatia adiciona 10 testes
unitários (9 em todas as plataformas + 1 fora do Linux), sem mudar código de
produção:

- **Padrões da primeira execução**: grade, filtro "tudo", ordem da suíte
  crescente, tema do sistema, idioma `auto`, fechar para a bandeja, mostrar no
  desktop atual, checagem automática, notificar ligado, auto-update e
  prereleases desligados, coleções vazias.
- **`migrate()`**: limpa só os filtros removidos da barra
  (`Installed`/`Updates`/`NotInstalled` → `All`), preserva `All`/`Hidden` e não
  toca nos outros campos.
- **Direção do primeiro clique**: versão instalada/mais recente, data e
  frequência começam decrescentes; suíte, nome e status, crescentes.
- **Intervalos antigos**: `FourHours`/`Day` salvos continuam carregando e hoje
  significam "automaticamente" (5 min, mesmo rótulo de `Hour`); `Never` não
  agenda checagem. As opções oferecidas são só `Hour`/`Never`.
- **Valores salvos por versões antigas**: os cinco filtros, o sort removido
  `InspiredBy` (carrega como ordem da suíte), intervalos antigos e `Table`.
- **Arquivo parcial**: `{}` carrega como os padrões; campos presentes vencem e
  o resto vem dos padrões; campo desconhecido (versão mais nova) não impede o
  carregamento.
- **Round-trip JSON** com todos os campos e coleções preenchidos.
- **Nome do idioma**: no próprio idioma (`pt-BR` → "Português (Brasil)"),
  código sem diferenciar maiúsculas, `auto`/desconhecido no rótulo "Auto"
  (só igualdade afirmada, pois é traduzido).
- **Idioma CJK**: nome em inglês até a fonte daquele idioma estar instalada
  (`ja` → "Japanese" / "Japanese (日本語)"); a fonte de outro idioma CJK não
  conta; idioma sem CJK não é afetado.
- **Fora do Linux**: Flatpak/AppImage são sempre falsos e não há formato
  preferido padrão. No Linux isso depende do ambiente, então não é afirmado.

Limite: os testes afirmam o comportamento atual de compatibilidade; um valor de
enum desconhecido (ex.: filtro de uma versão futura) ainda faz o carregamento
inteiro falhar — mudar isso é decisão de produto, fora desta fatia.
