# XIR-9 fatia 3 — testes da crate ui-egui (2026-12-15)

Terceira fatia da XIR-9 (testes das crates centrais, 1 PR por crate):
`crates/ui-egui/src/model.rs` tinha 0 testes unitários e
`crates/ui-egui/src/local_time.rs` tinha 1.

## O que foi adicionado

- `model.rs`: 10 testes cobrindo os padrões de uma `AppEntry` nova;
  `release()`/`failure()`/`latest_label()` para cada resposta da consulta
  (Found/None/Failed/sem resposta, tag que não é versão); `installed_label()`
  com e sem versão; `has_download()` dos dois lados do contrato — app
  `sugyua/` só oferece o pacote Windows x64 com manifesto + `SHA256SUMS.txt`,
  app de outro dono casa pelo nome do asset; `status()` aguardando detecção
  só quando gerencia apps, mapeando cada resposta, e o caso especial do app
  `sugyua/` instalado sem pacote (nunca vira "update" impossível de baixar);
  tom e rank de cada `AppStatus` (rank sem empates, atenção primeiro); e
  `entry_status_text()` com job/pausa vencendo o status simples
  (reconectando > pausado; baixando sobre instalado lê como atualizando;
  outras fases caem no texto simples).
- `local_time.rs`: +1 teste de fronteiras de `civil_at` — virada de
  mês/ano, 29 de fevereiro bissexto, antes da época Unix, fuso de meia hora
  (UTC+5:30) e saturação nos dois extremos de `i64`.

Os testes não afirmam texto traduzido (o idioma atual é global): afirmam
tom, rank e que textos de estados diferentes diferem. Nenhum código de
produção foi alterado.

## Prova

- Prova negativa por mutação no CI: `status_rank(UpdateAvailable)` 0 → 7
  reprovou o CI; revertida antes do merge (detalhes no PR).
- CI do PR verde após a reversão (fmt + clippy, windows, Non-Windows,
  packaging-lint).

## Restante da XIR-9

Crates/módulos ainda sem fatia: `native` (manifest/login/source e outros
módulos grandes), `ui-egui` (motion/notes/settings/i18n já tem testes) e
`core` (módulos além de xiri). Próxima fatia sugerida: `ui-egui`
motion/notes ou `native` manifest/login/source.
