# XIR-9 fatia 11 — testes do settings_file.rs (2026-12-16)

`apps/xiri-launcher/src/settings_file.rs` tinha 4 testes (round-trip, preservar
o que o eframe guardou, arquivo temporário alheio, arquivo ausente/quebrado na
leitura). Esta fatia adiciona 6, sem tocar código de produção:

- salvar por cima de arquivo quebrado substitui o conteúdo e lê de volta;
- chave ausente e valor de tipo errado leem como `None`, sem pânico;
- salvar uma chave preserva as outras e sobrescreve só a sua;
- salvar onde um arquivo bloqueia a pasta é erro (não silêncio), e ler esse
  arquivo como settings é `None`;
- `remove_string` remove só a chave pedida e tolera chave inexistente;
- o caminho das settings termina em `app.ron` (arquivo do eframe), quando a
  plataforma tem pasta de storage.

Prova por mutação registrada no PR: fazer `save` ignorar o arquivo existente
reprova os testes de preservação; revertida antes do merge.
