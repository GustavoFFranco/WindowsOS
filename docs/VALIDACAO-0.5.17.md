# WindowsOS 0.5.17 • Revisão de 17/12/2026

## Como acessar

Clique com o botão direito no Dock e abra **WindowsOS**. O submenu oferece **Biblioteca**, **Rascunhos**, **Modo Foco** e **Meus widgets**. As mesmas quatro opções ficam em **Configurações → Início**.

**Biblioteca** e **Rascunhos** têm acesso independente e podem ser fixados na lateral. Trocar a matéria no foco mantém o acervo. Os livros abrem com um clique. O botão direito mostra as opções. Alterações de estante ou tipo só são confirmadas em **Salvar**. Clicar fora da caixa cancela a edição. A opção **Localizar** permite corrigir o caminho de um arquivo ausente.

**Modo Foco** compartilha um contador entre a ilha e a área de trabalho. O cartão completo assume o lugar do clássico quando termina de carregar. Se o completo for fechado ou desafixado, o clássico volta se estava selecionado. A posição original fica salva. Cartões de uma matéria têm prioridade sobre o cartão geral.

**Meus widgets** abre diretamente, com a opção **Sempre** para cartões independentes. Editar outro cartão preserva a janela dos sites abertos. O modo jogo segue a configuração de uma tela ou de todas as telas, inclusive para atalhos e widgets personalizados.

## Conferência na máquina

- O Windows Installer registrava a versão 0.5.15 e a inicialização automática usava o portátil 0.5.11. A atualização substituiu a instalação pelo MSI 0.5.17, encerrou a instância anterior normalmente e iniciou a nova. O registro de inicialização passou a apontar para o executável instalado.
- A conferência após a migração encontrou os mesmos 9 caminhos, sem duplicatas, 2 pastas acompanhadas e 1 estante criada. Os atalhos, aplicativos do perfil, preferências de exibição, posições de widgets e itens fixados foram preservados. O cartão completo estava desafixado, então foi mantido o clássico.
- A cópia local das preferências está em `%APPDATA%\ArcDockWin\backup-antes-0.5.17`. O aplicativo também salvou a configuração anterior à conversão em `%APPDATA%\ArcDockWin\studio\studio-before-catalog-*.json`. Essas cópias preservam as referências aos arquivos. Os livros e documentos originais permanecem em suas pastas.
- Mantivemos os portáteis antigos e o atalho versionado **WindowsOS-0.5**. Para abrir a versão atual pelo menu Iniciar, escolha **WindowsOS**.

## Testes e desempenho

A rodada final em perfis descartáveis passou em 49 testes comuns e 12 verificações adicionais com `packaging/validate_windowsos.ps1`. Uma inspeção separada do Dock com uma cópia da lista de itens fixados também passou. Ao todo, 62 testes do projeto passaram. Ficaram fora desta rodada seis testes opcionais relativos à atividade de aplicativos, áudio, automação de janelas, NoteCraft, clima e notificações.

| Área | Verificação |
| --- | --- |
| Biblioteca | Migração de dois perfis, caminhos repetidos, pastas, exclusões, busca sem acentos, 22 livros e 3 rascunhos de exemplo. |
| Atualização automática | Em um perfil temporário, o painel instalado detectou uma apostila nova em 61 segundos. Não repetiu o primeiro livro, não reincluiu o PDF ignorado e deixou o DOCX fora da estante. |
| Comandos de arquivo | O WebView2 enviou uma solicitação de abertura para um livro e outra para um rascunho. O teste interceptou os pedidos antes de chamar o leitor externo. O menu, a edição, o cancelamento e a confirmação foram exercitados na interface. |
| Foco | Início, pausa, acréscimo de tempo, retomada, fim, resumo diário e cartões com 222, 255 e 340 pixels de largura. O teste verificou o retorno do cartão clássico nos modos agrupado e livre e a tela contendo apenas o cronômetro. |
| Jogos | Teste com janelas sem bordas em telas de 1920 × 1080 e 1080 × 1920. Incluiu ocultação e retorno dos cartões. A validação usou janelas de teste, sem abrir um jogo comercial. |
| Dock e ilha | 15 itens detectados, todos com ícones. Layouts de 16, 32 e 64 itens sem cortes em 1366 pixels. Testes de grupos de pastas, clique na ilha e recebimento de arquivo. |
| Demais áreas | Configurações em duas larguras, movimentação de tarefas, criação e edição de eventos, recorrência, exportação e sincronização local da agenda. |

Na amostra de 6 segundos com a versão instalada, o Dock e o processo de recuperação usaram cerca de 0,34% de CPU e 37,9 MB de memória privada. O painel auxiliar usou 27,4 MB e os processos WebView2 ligados a ele somaram 190,5 MB. A janela curta mede apenas aquele momento de uso. Não avalia carga prolongada nem navegação em sites pesados.

O instalador e o executável de teste estão sem assinatura digital. O SHA-256 do executável extraído do MSI e o do arquivo instalado coincidem com o executável avulso. A versão registrada pelo instalador foi conferida. A inicialização foi verificada pela configuração, sem reiniciar o Windows.
