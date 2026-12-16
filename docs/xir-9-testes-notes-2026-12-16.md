# XIR-9 fatia 13 — testes do notes.rs (2026-12-16)

`crates/ui-egui/src/notes.rs` tinha 2 testes (classificação básica das notas geradas pelo GitHub e a dobra após seis mudanças). Esta fatia adiciona 4, sem tocar em código de produção:

- `classify` apara espaços, aceita título sem espaço após os `#` (`#tag`, `##` vazio) e exige o espaço do marcador de bullet (`*no space` e `-` sozinho são texto).
- O link anexado ao bullet só conta quando é o último trecho da linha e é `https://`; com dois candidatos, o último é o link e o primeiro fica no texto.
- `fold_at` conta bullets, não linhas: sete bullets nunca dobram (mesmo com título acima); oito dobram antes do sétimo, com linhas de texto no meio ou não.
- `full_changelog` só aceita o prefixo exato `**Full Changelog**: ` numa linha de texto e um link seguro (`safe_web_link`): `http:`, `javascript:`, autoridade com `@`, endereço vazio e prefixo divergente são recusados; título/bullet/linha em branco nunca carregam o link.

Prova por mutação no CI: trocar `bullets <= SHOWN + 1` por `bullets <= SHOWN` em `fold_at` reprovou o job windows (sete bullets passariam a dobrar); mutação revertida antes do merge. Limite: `show`/`draw` (desenho no egui) seguem sem teste nesta fatia — a lógica pura por trás deles é o que ficou coberto.
