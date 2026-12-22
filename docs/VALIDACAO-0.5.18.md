# WindowsOS 0.5.18

## Como começar

1. Clique no logotipo do WindowsOS na barra superior. Abra **Biblioteca**, **Modo Foco** ou **Widgets**. Cada entrada tem um ícone e um botão para fixar no Dock. A busca e o menu de contexto do Dock também dão acesso às três janelas. O instalador cria três atalhos no menu Iniciar.
2. Em **Widgets → Galeria**, escolha um tamanho e clique em **Adicionar**. Para montar a disposição da referência, use **Adicionar os 14**. Os cartões extras continuam na mesa. **Desfazer disposição** retorna ao último conjunto salvo antes de uma mudança de posição, tamanho ou seleção.
3. Arraste pela parte superior de um cartão. Clique com o botão direito para configurar, trocar o tamanho ou retirar da mesa. **Organizar** recalcula as posições. **Trocar monitor** leva o conjunto à próxima tela. **Bloquear posições** evita deslocamentos acidentais.
4. Arraste cada janela pelo título ou pela parte livre da lateral. Use o canto inferior direito para redimensionar e **Esc** para voltar das opções ou recolher a janela. As três janelas podem permanecer abertas ao mesmo tempo e compartilham o mesmo processo auxiliar do WindowsOS.

Os tamanhos P, M e G ocupam respectivamente uma célula, duas na horizontal e quatro em quadrado. A grade ajusta as dimensões ao espaço disponível. A mesa utiliza apenas os contornos dos cartões como área clicável. A versão clássica de um cartão equivalente fica oculta enquanto o novo estiver ativo. A escolha anterior fica guardada. Os cartões criados pelo usuário ficam em **Personalizados** e **Criar e importar**.

## Os 14 da referência

| Widget | O que fazer |
| --- | --- |
| Calendário | Consulte o mês e os compromissos. Abra a agenda para criar ou editar. A opção de privacidade da ilha oculta os títulos. |
| Fones Bluetooth | Confira conexão e nível de bateria quando o dispositivo fornecer esse dado ao Windows. |
| Bolsa e moedas | Escolha ativos e pares de moedas nas opções. O painel consulta as cotações a cada 15 minutos enquanto estiver ativo. |
| Notas | Abra o editor da nota rápida. A nota também aparece no painel lateral. |
| Kanban | Clique nas tarefas para avançar entre A fazer, Aguardando e Concluído. |
| Tempo de uso | Alterne entre dia e semana. A contagem local começa ao ativar o cartão e considera a atividade recente de teclado ou mouse. |
| Música | Use os controles e a barra de progresso disponíveis na sessão de mídia do Windows. |
| Fotos | Selecione a imagem ou uma pasta de fotos e ajuste o intervalo da apresentação. |
| Central multimídia | Organize aplicativos e links de música, podcasts e TV com capas escolhidas por você. |
| Tarefas | Use a mesma lista do Kanban para criar e concluir itens. |
| Jogos | Adicione um aplicativo, atalho ou link. Escolha a capa e, se desejar, inclua gênero, preço e nota. A seção Jogados acompanha aberturas pelo cartão. |
| Relógio mundial | Configure até quatro cidades e compare o horário local com o do computador. |
| Clima | Escolha a cidade para ver as condições atuais e a previsão por hora. O tamanho G também oferece a previsão por dia. |
| Bateria | Veja a carga e a alimentação do computador quando houver bateria. |

A Central multimídia e Jogos usam a sua seleção de atalhos. Capas, notas e preços são manuais. O aplicativo não consulta catálogos de streaming ou lojas de jogos.

## Mais 12 opções

- **Desempenho**, **Armazenamento**, **Rede** e **Dispositivos** mostram recursos do computador e acessórios.
- **Leitura recente**, **Atalhos**, **Documentos** e **Downloads** abrem livros, aplicativos, sites e arquivos nos formatos aceitos. A lista de documentos usa a data de modificação da pasta Documentos.
- **Hidratação** tem um contador diário. **Conversor** calcula distância, peso e temperatura. **Área de transferência** só consulta o texto ao clicar em **Ler** e exibe até 500 caracteres. **E-mail** abre o programa de e-mail ou o webmail configurado, sem sincronizar a caixa de entrada.

## Aplicativos e privacidade

**Biblioteca** mantém livros e rascunhos separados do perfil de estudo. **Fixar atalho** cria um acesso móvel e **Sobre janelas** permite mantê-lo acima das demais janelas. O clique abre o livro, o botão direito traz opções e um clique fora da caixa cancela a edição.

**Modo Foco** mantém a duração, o nível, os aplicativos e os materiais de cada perfil. O cronômetro é compartilhado com a ilha. O silêncio das notificações do Windows continua sob controle do usuário em **Não incomodar**.

**Ilha dinâmica** mostra o símbolo de cabo na mudança de conexão para Ethernet. O Wi-Fi mantém seu símbolo. Outros tipos de rota usam um símbolo genérico de rede.

A contagem de tempo fica no arquivo local `studio/desktop-time.json` por cerca de sete dias. Guarda totais por hora. O WindowsOS não grava teclas, títulos de janela ou áudio para essa medição. As janelas e os widgets usam o WebView2 do Windows.

A consulta de clima usa [Open-Meteo](https://open-meteo.com/). O widget de mercado consulta [brapi](https://brapi.dev/docs/acoes) e [AwesomeAPI](https://docs.awesomeapi.com.br/api-de-moedas). O IBOV exige uma chave da brapi com acesso ao índice, lida da variável local `WINDOWS_OS_BRAPI_TOKEN`. A consulta sem essa chave fica indisponível. As cotações dependem dos serviços e podem ter atraso.

## Referências e imagens

A grade parte da imagem enviada. A organização por tamanhos e o acesso por contexto também consideram as orientações de [widgets do macOS](https://support.apple.com/pt-br/guide/mac-help/mchl52be5da5/mac) e [widgets do Windows](https://learn.microsoft.com/windows/apps/design/widgets/widgets-design-fundamentals).

As capturas são da interface em perfis de teste, com dados de exemplo. Os gráficos de mercado nas capturas da mesa usam consultas realizadas durante o teste. As imagens mostram a superfície dos cartões sem o papel de parede pessoal. Na área de trabalho, o espaço entre os cartões fica livre.

## Verificação da versão instalada

Em 22 de dezembro de 2026, a bateria final de testes do projeto passou em **53 testes gerais** e **13 verificações adicionais** no Windows com perfis isolados. Uma consulta pública separada confirmou a previsão de São Paulo, com 5 horários futuros e 7 dias. As consultas de mercado confirmaram PETR4, USD/BRL e VALE3. O teste de IBOV sem credencial recebeu a resposta de autenticação esperada.

| Verificação | Resultado |
| --- | --- |
| Menu e Dock | Abertura das três janelas e verificação de fixar e desafixar sem mudar a ordem dos demais ícones no perfil de teste. |
| Galeria | Os 26 cartões geraram conteúdo nos tamanhos P, M e G. A disposição dos 14 foi verificada sem colisões em áreas de 1920 × 1010, 1366 × 700, 1080 × 1770 e 970 × 530. Foram capturadas as três primeiras. |
| Temas | Corrigido e testado o contraste do fundo e da navegação lateral na Biblioteca e no Modo Foco em tema claro. |
| Rede | Verificadas as rotas de Ethernet, Wi-Fi e túnel, além dos símbolos na ilha, por meio de testes automatizados. Não houve troca física de cabo nesta rodada. |
| Instalação | O instalador retornou código 0. O executável extraído, o portátil e o instalado têm o mesmo SHA-256. Os pacotes de teste não têm assinatura digital. |
| Atalhos do Windows | Os três atalhos têm ícones próprios e abriram janelas diferentes. Recolher Biblioteca e Modo Foco manteve a galeria disponível. |
| Retomada da mesa | Duas inicializações do componente instalado com perfil temporário restauraram os 14 cartões. A simulação do estado de jogo ocultou e reexibiu a mesa nas duas rodadas. |
| Preservação | Os arquivos de perfil, itens fixados, posição dos cartões, controle, configurações, agenda e prateleira coincidiram por hash com a cópia anterior. A integridade dos dados de perfil foi conferida. |

A validação de instalação antecedeu o alerta do Defender. A distribuição de pacotes permanece suspensa; consulte SECURITY.md.

A validação usou o modo de jogo simulado e dados de exemplo para agenda, mídia e periféricos. Não houve instalação de jogo, pareamento de fones, uso do microfone ou autenticação em serviços. O conjunto de 14 está disponível na galeria e não foi imposto ao perfil em uso.
