# XIR-9 fatia 18 — testes de catalog.rs e protocol.rs (2026-12-16)

Só testes (+ este doc); nenhum código de produção alterado.

## catalog.rs: 2 → 6 testes

- `urls_and_bundle_id_follow_the_id_and_repo`: para os 13 apps, `bundle_id`, `repo_url`,
  `releases_url` e `website` derivam de `id`/`repo`; `by_id` é exato (sem dobrar caixa,
  `printcraft` não resolve, o launcher não está na suíte, vazio é `None`).
- `only_pdfcraft_carries_former_names_and_every_app_is_fully_described`: nomes e cores
  únicos, tagline não vazia, tinta clara ≠ escura; só o PdfCraft tem stems/names antigos.
- `suite_display_order_is_locked`: a ordem de exibição dos 13 ids fica travada.
- `launcher_constants_agree_with_each_other`: `LAUNCHER` × `LAUNCHER_ID`/`LAUNCHER_REPO`,
  URLs do launcher, fora da suíte; todo repo da suíte vive sob `GITHUB_OWNER`.

## protocol.rs: 2 → 7 testes

- `origin_and_source_labels_and_saved_names_are_stable`: rótulos exatos de `Origin`/`Source`,
  nomes serde salvos (renomear variante quebra aqui antes de quebrar respostas salvas),
  variante desconhecida é erro; `PAUSED`/`CANCELLED`/`INSTALL_CANCELLED` distintos.
- `backend_options_default_empty_and_round_trip`: padrão vazio, `{}` = padrão, campo
  desconhecido de build mais novo é ignorado, round-trip completo e `per_app` serializado
  em ordem de app (BTreeMap).
- `install_locations_parse_partially_and_an_empty_override_still_wins`: parse parcial
  (só raiz / só por-app) e override presente mas vazio vence a raiz (nunca cai para ela).
- `latest_release_variants_round_trip`: `None`/`Failed`/`Found` round-trip; desconhecido é erro.
- `backend_trait_defaults_serve_the_builtin_catalog`: backend mínimo sem sobrescrever os
  padrões serve o catálogo embutido na ordem da suíte e não é dinâmico.

## Limites

- `Command`/`Event`/`JobPhase` são enums de transporte sem lógica própria: cobertos só
  indiretamente (o `Fake` compila contra o trait). Serialização deles não existe por desenho.
- O comentário de `LAUNCHER` cita bundle id `io.github.sugyua.xiri-launcher`, mas
  `LAUNCHER.bundle_id()` devolve `ai.storyteller.xiri-launcher`; nenhum teste trava isso
  porque qual dos dois é o certo é decisão de produto, não de teste.
