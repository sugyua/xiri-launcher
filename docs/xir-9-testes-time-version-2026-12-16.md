# XIR-9 fatia 19 — testes de `time.rs` e `version.rs` (crate core)

Data: 2026-12-16. Branch `muse/xiri-launcher/xir-9-fatia-19`.

## Contagem

- `crates/core/src/time.rs`: 4 → 7 testes.
- `crates/core/src/version.rs`: 3 → 6 testes.

## O que passou a ser coberto

- `parse_rfc3339`: separador espaço, `t`/`z` minúsculos, zona ausente, espaços
  ao redor, offset negativo, fração de segundo truncada, segundo bissexto
  (23:59:60 rola para o dia seguinte) e dia além do mês (2026-02-30 →
  2026-03-02, comportamento documentado).
- Rejeições: mês/dia zero, dia 32, hora 24, minuto 60, segundo 61,
  separadores errados, offset sem dois-pontos ou fora da faixa.
- `civil_from_unix` antes da época (segundos negativos) e `ago_kind` nos
  extremos de `i64` sem overflow (subtração saturante).
- `version::parse`: prefixo `V`, duas partes com `v`, duas partes com
  pré-release/build, `~` do Debian sem revisão; zeros à esquerda e quatro
  partes rejeitados.
- `parse_package`: epoch com duas partes, revisão numérica após pré-release
  removida sem apagar pré-release de palavra, quatro partes lidas como
  X.Y.Z, primeiro X.Y.Z dentro de texto, número grande demais rejeitado.
- Ordenação: cadeia de precedência de pré-releases da especificação semver,
  identificadores numéricos comparados numericamente (rc.10 > rc.2), build
  metadata nunca desempata, exceção do instalado só-numérico limitada aos
  mesmos números.

## Correção encontrada pelos testes

O offset de `parse_rfc3339` aceitava qualquer caractere no lugar dos
dois-pontos (`+02x00`) e valores fora da faixa (`+24:00`, `+02:60`). Agora
exige `:` e hora ≤ 23 / minuto ≤ 59. O GitHub sempre manda `Z`, então nada
muda no uso real; é só a validação que o formato promete.

## Limites

- `days_from_civil` segue coberto só via `parse_rfc3339`.
- Anos fora da faixa de 4 dígitos não são aceitos pelo parse (limite atual,
  registrado sem teste de comportamento novo).
