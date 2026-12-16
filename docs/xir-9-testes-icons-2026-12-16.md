# XIR-9 fatia 12 — testes do `icons.rs` (ui-egui)

Data: 2026-12-16. Tarefa do backlog: XIR-9 (testes das crates centrais, fatiada por arquivo).

## Antes / depois

- `crates/ui-egui/src/icons.rs`: 1 → 7 testes. Nenhum código de produção alterado.

## O que passou a ser coberto

- `desaturate`: valores exatos de luminância (branco 255, verde puro 150, azul puro 29),
  alfa preservado e pixel parcial no fim do buffer intocado.
- `app`: Destinia tem ícone próprio em qualquer caixa (`destinia`/`DESTINIA`/`Destinia`);
  qualquer outro id (incl. vazio) cai na marca Xiri embutida.
- `social`: os 8 serviços do catálogo têm logo; serviço desconhecido, caixa errada ou
  vazio devolvem `None`.
- `artcraft_logo`/`artcraft_mark`: wordmark claro × escuro são arquivos distintos,
  proporção largura/altura entre 8 e 10, marca presente.
- `register_icon`: rejeita ícone acima de 512 KiB, não-PNG (incl. vazio) e dimensões
  acima de 1024 px, com as mensagens atuais; um PNG válido é servido por `app_image`
  em cor e em cinza, e app sem ícone registrado segue com o fallback embutido.

## Limites

- Os testes conferem presença/distinção dos bytes embutidos, não o desenho na tela.
- Restam arquivos grandes da ui-egui/apps/native com cobertura parcial (ex.: `views.rs`,
  `app.rs`, `backend.rs`, `install.rs`) para fatias seguintes da XIR-9.
