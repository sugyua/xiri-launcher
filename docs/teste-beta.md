# Roteiro de teste manual do beta — Xiri Launcher (Windows)

> **Para quem testa:** este roteiro fecha a lacuna registrada no README —
> "compilação e testes automatizados aprovados; teste manual no Windows e
> instalação real de programas ainda pendentes". Ele foi escrito para a
> **0.1.0 Beta 2** (pacote portátil Windows x64 publicado na Release
> `v0.1.0-beta.2`), mas serve para betas seguintes trocando a versão.
> Executar o roteiro e registrar os achados é a tarefa seguinte (XIR-5);
> este documento é só o roteiro.

## Como usar

- Faça os passos **na ordem**, marcando **passa** ou **falha** em cada um.
- "Resultado esperado" é o critério: se acontecer outra coisa, é falha —
  anote o que apareceu (texto exato da mensagem, captura de tela se der)
  em vez de tentar consertar na hora.
- Não pule os passos de segurança (checksum, cópia de teste do Destinia):
  eles existem para o teste nunca arriscar a instalação real.
- Tempo estimado: 30–45 minutos na primeira vez.

## 0. Identificação (preencher antes de começar)

| Campo | Valor |
| --- | --- |
| Data/hora do teste | |
| Versão testada (ex.: 0.1.0 Beta 2) | |
| Origem do pacote (link da Release) | |
| SHA-256 do ZIP conferido (passo 1.3) | sim / não |
| Windows (versão e build, ex.: 11 24H2) | |
| PC (CPU/RAM, se souber) | |
| Internet durante o teste | sim / não (anotar onde faltou) |
| Instalação anterior do Xiri no PC | nenhuma / Beta 1 / outra |

## 1. Baixar e conferir o pacote

1. Abra a Release da versão em
   <https://github.com/sugyua/xiri-launcher/releases> e baixe **os dois**
   arquivos: `xiri-launcher-<versão>-windows-x64-portable.zip` e
   `SHA256SUMS.txt`.
   - **Esperado:** os dois arquivos baixam; o ZIP tem tamanho de
     ~10 MB (Beta 2: 10.353.607 bytes). O botão **Code → Download ZIP**
     **não** serve — ele baixa só o código-fonte, sem o executável.
2. Não abra o ZIP ainda. Abra o PowerShell na pasta de downloads e rode:

   ```powershell
   Get-FileHash .\xiri-launcher-*-windows-x64-portable.zip -Algorithm SHA256
   Get-Content .\SHA256SUMS.txt
   ```

3. Compare o hash calculado com o do `SHA256SUMS.txt`.
   - **Esperado:** hashes idênticos. Se diferirem, **pare o teste**,
     apague o ZIP, baixe de novo e registre a divergência — nunca execute
     um pacote cujo checksum não bate.

## 2. "Instalar" o beta (pacote portátil)

A Beta 2 é **portátil**: não há instalador MSI nesta Release (os scripts
em `packaging/windows/` são do lado de quem compila o pacote, não de quem
testa). "Instalar" aqui é extrair numa pasta própria.

1. Crie uma pasta de teste, por exemplo `C:\Testes\XiriBeta2\`, e extraia
   o ZIP inteiro dentro dela (botão direito → Extrair tudo).
   - **Esperado:** na raiz da pasta extraída estão `xiri-launcher.exe` e
     `VERSION` lado a lado (o auto-update exige os dois juntos), além da
     documentação e licenças.
2. Anote se existe um arquivo `portable.txt` ao lado do executável.
   - **Esperado:** se existir, as configurações ficam em
     `XiriLauncherData\` dentro da própria pasta; se não existir, ficam
     em `%APPDATA%\Xiri Launcher`. Isso decide onde olhar no passo 8 —
     anote qual caso é o seu.

## 3. Primeiro uso

1. Dê dois cliques em `xiri-launcher.exe`.
   - **Esperado:** a janela do Xiri Launcher abre sem pedir login, token
     ou GitHub CLI, e sem instalar nada (nada de Rust). Se o Windows
     mostrar um aviso de proteção (SmartScreen), anote o texto exato e
     só continue se o checksum do passo 1 conferiu.
2. Aguarde o catálogo carregar.
   - **Esperado:** aparecem os programas/jogos públicos do perfil
     `sugyua` (grade de cartões), sem erro de rede. Anote quantos itens
     aparecem e se algum ícone falta.
3. Use **Buscar aplicativos** com um termo conhecido (ex.: `destinia`) e
   depois limpe a busca.
   - **Esperado:** a lista filtra enquanto digita e volta inteira ao
     limpar; buscar um termo inexistente mostra lista vazia, sem travar.
4. Alterne **Grade** ↔ **Tabela** e os filtros **Instalados** /
   **Atualizações** / **Não instalados**.
   - **Esperado:** as duas visões mostram os mesmos programas; os
     filtros não mostram erro nem somem com itens sem explicação.
5. Feche a janela e abra o Xiri de novo.
   - **Esperado:** abre na mesma visão/filtro em que você deixou (as
     configurações persistem entre aberturas).

## 4. Adicionar um programa local e lançar

Use um programa inofensivo que já exista no PC (por exemplo, uma cópia de
um `.exe` qualquer numa pasta de teste) — o objetivo é testar a
associação, não o programa.

1. No catálogo, abra um repositório **sem instalação automática**
   configurada (a tela diz "A instalação automática não está
   configurada…") e clique **Associar programa local…** →
   **Escolher programa…**.
   - **Esperado:** abre o seletor de arquivos pedindo um programa EXE ou
     PowerShell; cancelar o seletor não muda nada.
2. Escolha o programa de teste e confirme.
   - **Esperado:** o item passa a constar como instalado/associado, sem
     copiar nem mover o arquivo original.
3. Clique **Abrir** no item associado.
   - **Esperado:** o programa abre; o Xiri continua aberto e utilizável.
     Feche o programa lançado.
4. Feche e reabra o Xiri.
   - **Esperado:** a associação continua lá (persistiu).

## 5. Remover da biblioteca (sem apagar arquivos)

1. No mesmo item, use **Remover da biblioteca…** e leia o diálogo antes
   de confirmar.
   - **Esperado:** o diálogo avisa que o programa sai da biblioteca, mas
     **os arquivos e dados continuam no computador**.
2. Confirme a remoção e confira a pasta do programa de teste no Explorer.
   - **Esperado:** o item volta a "não instalado" no Xiri e o arquivo
     original continua intacto no disco.

## 6. Instalar um programa pelo Xiri (quando houver pacote)

Só execute se algum item do catálogo oferecer **Instalar** (pacote ZIP
portátil verificado). Se nenhum oferecer, marque "não se aplica" e anote
— isso também é um achado do beta.

1. Clique **Instalar** e acompanhe o progresso (**Baixando…** →
   **Instalando…**). Teste **Pausar download**/**Retomar download** uma
   vez, se aparecerem.
   - **Esperado:** progresso visível o tempo todo; pausar e retomar não
     corrompe a instalação; cancelar mantém o download para a próxima
     tentativa, como a mensagem promete.
2. Ao terminar, clique **Abrir**.
   - **Esperado:** o programa instalado abre a partir do Xiri.
3. Use **Desinstalar…** nesse item e confirme.
   - **Esperado:** o diálogo explica o que será removido e que documentos
     e configurações ficam; ao final, o item volta a "não instalado" e
     não sobra pasta órfã óbvia na pasta de instalação.

## 7. Seção Destinia · atualizações (com cópia de teste)

**Nunca teste isto na instalação real do Destinia.** Faça uma cópia da
pasta do jogo (ou de uma instalação antiga) em `C:\Testes\DestiniaTeste\`
e aponte o Xiri para a cópia. Detalhes em
[DESTINIA_UPDATES.md](DESTINIA_UPDATES.md).

1. Na seção **Destinia · atualizações**, clique **Verificar**.
   - **Esperado:** mostra a versão disponível na Release pública, sem
     pedir login/token.
2. Clique **Escolher pasta** e selecione a **cópia de teste** (precisa
   conter `VERSION`, `game`, `host` e `host_zoom`).
   - **Esperado:** o Xiri aceita a pasta e memoriza o caminho; apontar
     para uma pasta inválida mostra erro claro, sem travar.
3. Com o Destinia fechado, clique **Baixar e instalar atualização** e
   confirme pasta e versão no diálogo.
   - **Esperado:** baixa o ZIP Windows, confere o SHA-256, substitui só
     os arquivos do pacote, **não apaga** arquivos extras da cópia e
     cria a subpasta `.xiri-destinia-backup-…` na raiz da cópia.
     `game`, saves e perfis da cópia ficam intactos.
4. Abra o Destinia a partir da cópia atualizada (se as dependências dele
   estiverem presentes) ou, no mínimo, confira que `VERSION` mudou para
   a versão instalada.
   - **Esperado:** versão nova registrada; nenhum arquivo da instalação
     real foi tocado.

## 8. Atualização do próprio Xiri e configurações

1. Clique **Verificar atualização do Xiri**.
   - **Esperado:** se não houver Release mais nova, informa que está
     atualizado; se houver, oferece **Atualizar Xiri Launcher** (nunca
     atualiza sozinho, sem clique). Só aceite atualizar se for parte do
     plano do teste — e anote o resultado: baixa, confere checksum,
     fecha, reabre já na versão nova, mantendo configurações.
2. Abra **Configurações**, mude uma opção visível (ex.: notificar
   atualizações), feche e reabra o Xiri.
   - **Esperado:** a opção continua como você deixou.
3. (Opcional, se der) Desconecte a internet e reabra o Xiri.
   - **Esperado:** o catálogo em cache aparece com aviso de offline, ou
     um erro claro e acionável — nunca janela travada ou fechamento
     silencioso. Reconecte depois.

## 9. Desinstalar o Xiri (portátil)

1. Feche o Xiri (confira também o ícone na bandeja do sistema, se
   houver: **Sair do Xiri Launcher**).
2. Apague a pasta de teste inteira (`C:\Testes\XiriBeta2\`).
   - **Esperado:** apaga sem erro de "arquivo em uso".
3. Se o passo 2.2 indicou configurações em `%APPDATA%\Xiri Launcher`,
   confira se a pasta existe e anote o conteúdo (não precisa apagar —
   mas registre que ela fica para trás; apagar é opcional e deve ser
   decisão consciente, pois some com associações e preferências).
   - **Esperado:** nenhum outro resíduo óbvio (atalhos, entrada em
     "Aplicativos instalados" do Windows) — o portátil não se registra
     como programa instalado. Se encontrar algum, é achado: anote.

## 10. Registro do resultado

Ao terminar, preencha e guarde junto com as capturas:

| Passo | Passa/Falha/Não se aplica | Observação (mensagem exata, captura) |
| --- | --- | --- |
| 1. Baixar e checksum | | |
| 2. Extrair (portátil) | | |
| 3. Primeiro uso | | |
| 4. Associar e lançar | | |
| 5. Remover da biblioteca | | |
| 6. Instalar pelo Xiri | | |
| 7. Destinia (cópia) | | |
| 8. Auto-update/configurações | | |
| 9. Desinstalar | | |

- **Critério de aprovação do beta:** passos 1–5 e 9 passando; 6–8
  passando ou "não se aplica" justificado. Qualquer falha vira issue no
  repositório com a tabela acima, a identificação do passo 0 e as
  capturas — é o registro que a tarefa XIR-5 pede.
- Defeito que apaga arquivo do usuário, instala sem checksum ou trava
  sem mensagem é **bloqueante**: pare, registre e avise antes de
  continuar o roteiro.
