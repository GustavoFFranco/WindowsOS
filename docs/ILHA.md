# WindowsOS 0.5.17 para Windows 11 x64

## Modo Foco

Abra **Configurações → Início → Modo Foco**. Escolha o perfil no topo. Escreva um objetivo, selecione **15**, **25**, **50** ou clique em **Outra** e digite de 1 a 180 minutos. Ao sair do campo, o novo tempo fica salvo. Selecione o nível e clique em **Iniciar foco**.

| Nível | O que acontece na ilha |
| --- | --- |
| Leve | Mantém os avisos que você já ativou. |
| Equilibrado | Suspende as cópias das notificações dos aplicativos. É o nível inicial. |
| Intenso | Também silencia os avisos rotineiros de agenda, energia, conexões, clima e desempenho. |

Os três níveis preservam alertas de bateria baixa, o retorno dos controles de volume e os indicadores de ligação e gravação. Mude de nível sem reiniciar o contador. A pausa e o intervalo suspendem o filtro. Os avisos descartados ficam fora da fila da ilha.

Use **Não incomodar no Windows** para abrir as configurações de notificações do sistema. O WindowsOS consulta se há uma sessão de Foco do Windows ativa quando o sistema permite. Essa informação é independente do estado de Não incomodar. Iniciar, pausar ou encerrar o contador local preserva as configurações do Windows.

### Controlar o estudo

- **Fixar widget** coloca um cartão na área de trabalho. Use o seletor para mudar o nível e o botão de ajustes para abrir o painel. Os atalhos extras aparecem quando há espaço. O cartão mantém a cor escolhida no editor.
- **Ilha dinâmica** mostra o tempo. Passe o mouse para pausar, retomar, somar cinco minutos ou encerrar. A seta expande a ilha e a engrenagem abre o painel de foco. A prateleira continua em outra aba.
- **+5 min** funciona também com a sessão pausada. O tempo extra vale apenas para a sessão atual.
- **Hoje** soma as sessões de foco concluídas no perfil e seus minutos, incluindo prorrogações. Pausas, intervalos e sessões encerradas antes do fim ficam de fora. Ao zerar, o painel oferece um intervalo. Você decide quando começar.
- **Preferências do perfil** permite escolher o tema do painel de foco, a duração do intervalo e a playlist. O tema inicial é escuro. Também há opções para usar o claro ou seguir o Windows. Em **Onde parei**, registre o próximo passo.

O resumo diário fica em `%APPDATA%\ArcDockWin\focus-day.json`. O cronômetro continua ao fechar o painel e para ao sair do WindowsOS. Até três aplicativos vinculados ao perfil aparecem como atalhos no painel. Abra **Aplicativos** para acessar os demais.

## Aplicativos no modo estudo

Abra **Configurações → Início → Modo Foco** e escolha o perfil. Em **Aplicativos**, use **Adicionar aplicativos** para selecionar executáveis .exe ou atalhos .lnk. Clique em **Abrir** para iniciar o programa. Cada perfil guarda seus próprios atalhos. **Remover** retira apenas o vínculo da lista.

O caminho precisa continuar disponível. Aplicativos da Microsoft Store precisam de um atalho .lnk que o Windows consiga abrir. Esta versão não faz uma busca automática de todos os aplicativos instalados.

O novo tipo de widget **Abrir no Opera GX** abre o endereço HTTPS em uma janela separada do navegador, usando a instalação padrão do usuário. Ele não incorpora a página no cartão. O login depende da sessão válida no Opera GX e ainda requer teste com o serviço desejado.

Se uma versão anterior estiver aberta, use o botão direito no Dock e escolha **Sair do WindowsOS** antes de abrir a nova versão. O processo adicional com `--guard` ajuda a restaurar a barra do Windows se o aplicativo falhar.

## Biblioteca, Rascunhos, Modo Foco e Meus widgets

Clique com o botão direito no Dock e abra **WindowsOS**. Escolha a área desejada. Os mesmos quatro acessos ficam em **Configurações → Início**. Você pode consultar os arquivos e administrar os widgets enquanto o cronômetro está ativo. As áreas compartilham um processo auxiliar com Microsoft Edge WebView2.

### Organizar os arquivos

**Biblioteca** reúne os livros e apostilas em PDF, EPUB, MOBI, AZW3, DJVU, CBZ e CBR. Use **Estantes e aparência** para criar uma estante por assunto, escolher a principal e ajustar tamanho, espaço e zoom. **Adicionar pasta** acompanha o primeiro nível da pasta a cada minuto enquanto o WindowsOS estiver aberto. Parar o acompanhamento mantém os livros já incluídos.

**Rascunhos** reúne textos, documentos de escritório, planilhas, apresentações e imagens. Tem busca e ordenação próprias. As duas áreas compartilham o tema de arquivos. Trocar a matéria no Modo Foco mantém a mesma biblioteca.

- Clique no livro ou documento para abrir no aplicativo associado pelo Windows.
- Use o botão direito para ver as opções. Em livros, escolha a estante e o tipo de material e confirme em **Salvar**. **Fechar**, **Esc** ou um clique fora da caixa descartam edições pendentes.
- Se o arquivo mudou de pasta, use **Localizar**. **Remover** exclui só a referência. O acompanhamento ignora o livro removido até você adicioná-lo manualmente.
- Use **Fixar atalho** em cada área para ter um acesso lateral independente. Arraste o ícone para reposicioná-lo.

A primeira abertura reúne os arquivos dos perfis anteriores. Em caso de caminhos repetidos, a entrada do perfil ativo tem preferência. O WindowsOS mantém uma cópia da configuração anterior em `%APPDATA%\ArcDockWin\studio\studio-before-catalog-*.json`. Os arquivos originais permanecem no lugar.

### Preparar uma matéria

1. Abra **Modo Foco**, vá até **Perfis de estudo** e digite o nome da matéria. Clique em **Criar perfil**. Use a lista do topo para trocar de perfil depois de encerrar uma sessão.
2. Preencha o objetivo e a anotação **Onde parei**. O aplicativo os salva localmente por perfil. Escolha a duração do foco no painel. Em **Preferências do perfil**, escolha entre 1 e 60 minutos de intervalo e salve o link da playlist de open.spotify.com.
3. Em **Prateleira**, guarde links HTTPS com nome para a matéria. O atalho **Biblioteca** abre o acervo geral do WindowsOS.
4. Use **Iniciar foco**. O mesmo contador aparece na ilha e no cartão de foco. Os atalhos Spotify e ChatGPT abrem os serviços pelos links no sistema. A conversa ocorre no ChatGPT. Nenhum material ou texto é enviado automaticamente.

### Vincular o NoteCraft

Em **NoteCraft**, clique em **Localizar NoteCraft** e escolha o arquivo `notecraft-cli.exe` ao lado de `notecraft.exe`. O vínculo anterior da instalação também serve. Clique em **Escolher pasta** e selecione a pasta que reúne os cadernos. Use a mesma biblioteca que você abre no NoteCraft.

Escolha um caderno e uma seção nas listas, ou digite os nomes e use os botões de criação. A seção fica vinculada ao perfil. A lista mostra as seções diretamente dentro do caderno. Com **Salvar como nova página** ou **Criar página no NoteCraft**, a anotação de até mil caracteres vira uma página datada. Para editar páginas existentes, use **Abrir NoteCraft** e localize a página na biblioteca. A anotação local continua salva. As observações sobre o envio manual no fim deste guia também se aplicam.

### Importar um widget do ChatGPT

Em **Criar e importar**, use **Copiar pedido para o ChatGPT**, cole o texto no chat e complete com sua ideia. Peça o arquivo JSON para baixar. Use **Importar JSON** para revisar o modelo, mudar a aparência e escolher **Sempre** ou uma matéria. O aplicativo aceita arquivos UTF-8 de até 64 KiB. Escolha **Só salvar** ou **Salvar e fixar**. Também é possível criar um cartão pelo formulário.

Os modelos incluem lista interativa, lembrete, relógio, foco, atalho para site, Opera GX e site incorporado. Um atalho abre o navegador padrão. **Abrir no Opera GX** inicia uma janela do Opera GX instalado e usa a sessão desse navegador. O cartão de site carrega a página em um navegador incorporado separado, com rolagem, e exige conexão. Na prévia aparece o endereço. Ao fixar um site, o WindowsOS passa a carregá-lo também nas próximas inicializações enquanto estiver ativo. Alguns sites exigem autenticação ou recursos indisponíveis, como pop-ups, permissões de dispositivo ou downloads. Nesse caso, use **Abrir no navegador**. A importação não executa código fornecido no JSON.

Em **Meus widgets**, fixe até 12 cartões personalizados. Mova pelo título, redimensione pelo triângulo e edite pelos três pontos. O botão de bloqueio fixa as posições. **Exportar** gera uma cópia do modelo, incluindo o texto e o endereço que você escreveu. A cópia não contém o caderno, o perfil, a posição nem as marcações da lista. Um perfil mostra seus próprios cartões e os compartilhados. Os cartões personalizados e os atalhos laterais seguem as opções de suspensão por monitor em **Configurações → Jogos**.

O WindowsOS salva o espaço de estudo em `%APPDATA%\ArcDockWin\studio\studio.json`. Os perfis mantêm separados os objetivos, as notas de estudo, os aplicativos, a Prateleira e os cadernos vinculados. O navegador de sites usa a mesma sessão entre perfis deste usuário. O painel clássico e sua nota rápida continuam independentes.

## Widgets na área de trabalho

Quando o cartão completo de foco termina de carregar, ele substitui o cronômetro clássico na área de trabalho. Só um cartão de foco fica visível. A configuração de uma matéria tem prioridade sobre a geral. Ao desafixar o completo, o clássico retorna se estava selecionado. A posição e a ordem dos cartões continuam salvas.

Abra **Configurações → Início → Widgets na área de trabalho → Configurar** e ative **Mostrar na área de trabalho**. Também dá para abrir as opções pelo ícone de monitor no painel de widgets. A opção começa desligada. Ao ativar pela primeira vez, aparecem Agenda, Tarefas, Modo Foco e Baterias.

| Cartão | Ao clicar |
| --- | --- |
| Agenda | Consulte o calendário, crie e edite eventos. |
| Tarefas | Adicione uma tarefa e mova cartões entre as colunas. |
| Notas | Edite a nota local ou envie uma cópia ao NoteCraft já configurado. |
| Modo Foco | Clique na parte de cima para acessar os controles ou na parte de baixo para iniciar, pausar ou retomar. |
| Baterias | Confira o computador e os acessórios que informam a carga ao Windows. |
| Foto | Escolha uma imagem local. |
| Clima | Pesquise a cidade e consulte a previsão do Open-Meteo. |

Clique no nome de um cartão para exibir ou ocultar. Use a seta ao lado para movê-lo para cima. Ao ocultar o último, o conjunto é desativado. O painel lateral mantém a própria lista e usa os mesmos dados. Notas e fotos escolhidas ficam visíveis para quem estiver vendo sua tela.

Por padrão, arraste qualquer cartão para mover o conjunto. Ative **Mover cartões separadamente** para arrastar um cartão de cada vez. Nesse modo, **Ctrl + clique** alterna o tamanho de cada cartão. **Bloquear posições** desativa a movimentação. No cartão de foco, clique na linha inferior para iniciar, pausar ou continuar. Com o painel fechado, o quadrado ao lado de uma tarefa marca a conclusão.

Em **Foto**, selecione uma imagem ou uma pasta. Use o botão de intervalo para alternar entre 5, 10 e 30 segundos, 1, 5, 15 e 60 minutos. As setas avançam ou voltam. São consideradas até 10 mil imagens da pasta, sem incluir subpastas, em ordem de nome. A exibição depende das miniaturas que o Windows consegue gerar. **Remover do painel** mantém os originais.

Em **Baterias**, alterne o limite de aviso de 5% a 30%, em passos de 5%. O alerta aparece na ilha quando o nível cruza o limite e os avisos estão habilitados. **Clima** inclui as próximas quatro horas e a previsão de sete dias.

No modo conjunto, o botão direito abre as opções de tamanho compacto, alinhamento e monitor. O aplicativo guarda uma posição para o conjunto no monitor escolhido. Ao trocar de monitor ou realinhar, a posição volta ao lado selecionado. A ordem e a posição ficam no arquivo local `desktop-widgets.json`.

O conjunto fica atrás das janelas de trabalho. Com **Configurações → Jogos → Suspender ao jogar**, os widgets somem no monitor em uso pelo jogo. Para ocultar em todas as telas, ative **Ocultar em todos os monitores**.

Os cartões atualizam ao salvar e fazem uma revisão periódica a cada 15 segundos. O cronômetro ativo acompanha os segundos. Com o cartão Clima visível e uma cidade configurada, a consulta usa as coordenadas dessa cidade a cada 30 minutos e tenta novamente após 5 minutos em caso de falha. A previsão requer internet.

## Dock

Em **Configurações → Dock**, clique em **Verificar** para recarregar os aplicativos e contar os atalhos repetidos, agrupados ou indisponíveis. Caminhos de discos desconectados continuam guardados. Clique em **Escolher…** para localizar um executável ou atalho. Também é possível arrastá-lo do Explorador.

O Dock reduz os ícones de acordo com o espaço disponível em cada monitor. O zoom e o movimento ao clicar respeitam **Configurações → Animações → Reduzir movimento**. Para manter o zoom e desativar só o movimento de clique, desmarque **Animar ícones ao clicar no Dock**.

A opção **Gaveta quando faltar espaço** está em **Configurações → Dock**. Quando os ícones ficariam menores que 34 pontos (ou que o tamanho escolhido, se menor), aparece um botão com três pontos à direita. Clique para abrir os itens restantes. O ponto ao lado de um nome indica uma janela aberta. Os grupos, o lançador e as pastas continuam disponíveis na lista. Desligue a gaveta se preferir reduzir todos os ícones na mesma linha.

Em **Configurações → Animações**, o botão **Usar os novos ícones animados** alterna o novo conjunto e os ícones anteriores. Os desenhos interagem com o zoom ao passar o mouse e com o clique. Há desenhos próprios para as funções do Windows e alguns aplicativos. Os demais mantêm a marca em uma base animada. Ícones .ico personalizados são preservados. Para ver as cores, desative **Ícones em preto e branco** em **Aparência do Dock**.

## Modo estudo no painel clássico

Abra **Painel de widgets** pelo botão direito do Dock e escolha **Modo Foco**. Os tempos iniciais de foco e pausa são 25 e 5 minutos. O contador usa os tempos do perfil ativo. Se o cartão estiver oculto, ative-o na engrenagem do painel.

O campo de estudo e a nota rápida são independentes. Cada um guarda uma anotação local de até 1.000 caracteres. **Enter** salva a anotação atual. Salve antes de sair do painel. Cada envio cria uma página nova, permitindo manter o histórico no NoteCraft.

Para vincular, abra **Configurações → Geral → Modo estudo · NoteCraft**. Selecione `notecraft-cli.exe` da instalação do NoteCraft, ao lado de `notecraft.exe`. Escolha a pasta de uma **seção** já existente dentro de um caderno. A seção contém o arquivo `_node.toml`. Depois clique em **Salvar e enviar ao NoteCraft** no painel de estudo ou de notas. Se a seção for sincronizada por outro programa, valem as regras de compartilhamento dessa pasta.

O envio é manual. O texto é entregue como argumento à ferramenta local do NoteCraft e pode aparecer na inspeção de processos durante o envio. Evite usar essa função com dados sigilosos. A anotação local fica preservada em caso de erro. Uma falha após a criação da página pode deixar uma página vazia no caderno. **Desvincular** remove a configuração local e preserva as páginas.

## Ilha dinâmica

Passe o mouse sobre a cápsula da barra superior para consultar a atividade em destaque. A ilha recolhe quando você afasta o ponteiro. Clique na cápsula para ver mídia e calendário. A prateleira tem uma aba própria. Você também pode abrir o painel pelo menu do Dock ou ajustar a abertura ao passar o mouse em **Configurações → Ilha dinâmica**.

- **Início.** A cápsula na barra mostra a capa da mídia e o indicador de reprodução. Ao passar o mouse, use os controles de faixa, reprodução e pausa. Clique na capa ou no título para abrir a ilha expandida. A barra de posição permite avançar ou voltar quando o player oferece esse comando ao Windows. A aba **Início** tem mídia e calendário. Use **+** para criar um evento ou abra o mês, selecione um dia e clique num evento local para editar título, data ou horário.
- **Prateleira.** Solte arquivos do Explorador no painel ou cole arquivos, links e texto. Um clique abre o arquivo ou link, ou mostra uma prévia do texto. O botão direito copia o item. O **×** retira a referência da prateleira. Arraste um arquivo da prateleira até uma pasta do Explorador para copiá-lo.


Em **Configurações → Ilha dinâmica**, ajuste a largura do painel e a espera para abrir ao passar o mouse. A ilha mostra até dois próximos compromissos. Para ligar uma agenda externa, use **Vincular .ics**.

Em **Configurações → Jogos**, a opção **Suspender ao jogar** oculta a barra e o dock no monitor usado por um aplicativo em tela cheia. Para jogos em janela, adicione o executável do jogo. As superfícies voltam ao sair do jogo ou trocar de aplicativo.

Em **Configurações → Geral**, importe ou exporte preferências de aparência e comportamento. Pastas locais, jogos, arquivos da prateleira e agenda ficam fora desse arquivo.


Arraste executáveis, atalhos ou pastas do Explorador até o Dock. Use **Grupos do Dock** no menu de contexto para criar grupos e selecionar seus membros. Clique com o botão direito em um aplicativo para escolher um ícone .ico ou voltar ao padrão. Dentro de Downloads ou de uma pasta aberta pelo Dock, solte arquivos para copiar. Segure Shift para mover. Você pode arrastar um item do painel para fora para copiá-lo.

Abra o **Painel lateral** pela barra superior, pelo menu do Dock ou pelo início das Configurações. Use a engrenagem para escolher, ordenar ou manter abertos os cartões do painel. Selecione o cartão **Clima** e escolha uma cidade para consultar a previsão do Open-Meteo. O **Modo estudo** funciona localmente e mostra o tempo restante e um aviso de conclusão na ilha.

Em repouso, a cápsula mostra uma atividade por vez. A prioridade é aviso, gravação do OBS, atividade detectada, sessão de estudo, mídia em reprodução e bateria do computador. A bateria só é exibida em computadores que informam o nível ao Windows.

Em **Configurações → Ilha dinâmica**, ajuste a duração dos avisos ou desative-os. Há avisos de energia, acessórios, rede, Bluetooth, volume e compromissos com horário, inclusive os importados de arquivos .ics. Por padrão, os avisos de agenda ocultam o título. O WindowsOS guarda os eventos e as edições no perfil local. Alterar título, data ou horário de um evento importado mantém intactos o arquivo de origem e sua cópia importada. Eventos em UTC ou com fuso reconhecido são exibidos no horário do computador. Eventos de dia inteiro mantêm a data.

Em **Configurações → Ilha dinâmica → Notificações de aplicativos → Configurar**, solicite a autorização do Windows. A ilha mostra o nome do aplicativo e abre a Central de Notificações. Você pode ativar a prévia do conteúdo ao passar o mouse.

Em **Configurações → Ilha dinâmica → Gravação do OBS**, conecte o servidor WebSocket local do OBS Studio usando a porta e a senha configuradas no OBS. A ilha mostra o tempo de gravação e o estado de pausa. A senha é usada durante a sessão e não é gravada no perfil.

Em **Configurações → Jogos → Monitor da ilha**, selecione uma das telas com barra superior. Ative a barra em todos os monitores para escolher uma tela secundária. Durante o jogo, a ilha fica na tela escolhida se ela estiver disponível e fora da área suspensa. A opção **Ocultar em todos os monitores** tem prioridade sobre essa escolha.

No **Painel lateral → Tarefas**, arraste os cartões entre **A fazer**, **Aguardando** e **Concluído**. A mudança é gravada no perfil local.

## Atividades na ilha

Em **Configurações → Ilha dinâmica**, ative separadamente **Atividade do ChatGPT** e **Chamadas e gravações**. As duas opções começam desligadas. O WindowsOS consulta controles de acessibilidade de aplicativos compatíveis e o estado das sessões de áudio. Não grava o microfone, não envia conversas e não aprova ações. Os contadores começam na detecção.

- **ChatGPT** indica resposta em andamento e pedidos de aprovação quando os botões específicos estiverem visíveis. Os nomes dos botões podem mudar com a versão e o idioma. A integração é voltada ao aplicativo Windows em português ou inglês. O uso em uma aba de navegador fica fora da detecção.
- **Ligação** depende de um botão de encerrar ou sair. Há regras para WhatsApp, Discord, Teams, Zoom e Telegram. Para iniciar a detecção, mantenha o aplicativo em primeiro plano ou com uma sessão de captura ativa. Uma janela já reconhecida pode ser acompanhada em segundo plano. O tempo de identificação varia com o aplicativo. Com apenas uma sessão ativa, você verá **Mic** ou **Voz** conforme a entrada e a saída de áudio. Com a janela minimizada, uma chamada pode passar para esse estado.
- **Gravando** acompanha o Gravador de Som do Windows por sessão de captura ou pelo botão para pausar. O Audacity aparece como microfone em uso. Uma sessão de captura ativa só indica que o aplicativo está usando o dispositivo.
- **ChatGPT Classic** também é reconhecido. O botão genérico de parar só conta quando o aplicativo apresenta um controle do modo ChatGPT. O modo Codex identificado pelo seletor fica de fora.
- **Ligação · Web** e **Gravando** usam os botões de encerramento ou pausa acessíveis no navegador em primeiro plano. A mesma janela pode continuar sendo acompanhada enquanto o botão estiver visível. A leitura do navegador é independente da consulta a aplicativos de ligação. Uma página com esses botões pode gerar um falso positivo. Trocar de aba ou minimizar pode interromper a indicação. O contador tolera duas leituras ausentes, o que pode atrasar a saída em alguns segundos. A indicação de gravação é comum para áudio e vídeo.
- **14 estados da ilha → Ver imagens** abre as imagens originais. Use as setas ou os dois grupos de sete. **Simular na ilha** mostra um exemplo marcado como prévia. Percentuais, nomes e horários da galeria são ilustrativos.

O ícone de música dá lugar à capa quando disponível. Com a bateria fora da tomada, a ilha usa o indicador de nível do Windows. O aviso de clima aparece ao receber a previsão solicitada no cartão Clima. Abra o painel de desempenho para ver a primeira leitura de CPU. Esses avisos dependem dos avisos da ilha estarem ativos.

Para repetir o teste offline, abra **teste_local.html** da pasta portátil no Edge, habilite **Chamadas e gravações**, clique em **Iniciar teste local** e mantenha a guia visível. O teste usa dois participantes no próprio PC, um tom gerado pelo programa e um vídeo sintético. Ao fechar a guia, as gravações temporárias são descartadas.

## Agenda e repetição

Abra a agenda e use **+**. Clique em **Repetição** para alternar entre evento único, diário, semanal, mensal ou anual. Ao editar uma série local, o formulário mostra a data inicial e salva a alteração para a série. Um compromisso mensal no dia 31 pula os meses que terminam antes dessa data. Selecione **Não repetir** para manter só a ocorrência inicial.

Em **Configurações → Ilha dinâmica** há três comandos.

| Comando | Resultado |
| --- | --- |
| Importar .ics | Substitui a cópia importada e encerra o vínculo anterior. |
| Vincular .ics | Consulta o arquivo escolhido a cada minuto. Aceita arquivo local ou em pasta sincronizada. Uma origem indisponível ou incompleta mantém a última cópia válida. Desvincular mantém os dados já importados. |
| Exportar .ics | Cria um arquivo novo com os eventos locais e suas regras de repetição. Escolha um nome livre. |

A sincronização é de leitura. As edições de eventos importados ficam no WindowsOS e valem para a ocorrência selecionada. A exportação é manual e separada. Não há login nem gravação direta em contas Google, Apple ou Outlook.

A leitura aceita iCalendar UTF-8 de até 2 MB, com séries diárias, semanais, mensais e anuais, datas extras, exclusões e ocorrências remarcadas. A cobertura de regras e fusos é parcial. Uma regra incompatível pode mostrar só o primeiro evento. O limite é de 128 séries, 2.200 ocorrências por série e 10.000 no total. A janela de expansão começa até 180 dias antes de hoje ou no início da série, o que for mais recente, e avança até 1.830 dias.
