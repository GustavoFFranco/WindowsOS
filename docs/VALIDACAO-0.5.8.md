# WindowsOS 0.5.8 • validação de 14 de dezembro de 2026

## Atualização a partir da 0.5.7

Feche a versão anterior pelo menu **Sair do WindowsOS** antes de abrir a nova. Quem utiliza o ZIP pode extrair a nova versão em outra pasta. A versão portátil e a instalada usam o mesmo perfil local. O MSI atualiza a instalação por usuário. Atalhos externos que apontam para um executável portátil antigo continuam apontando para a versão antiga.

O novo desenho dos ícones e a gaveta vêm ativados. Os controles de atividade que consultam outros aplicativos ficam desativados até que você os ligue em **Configurações → Ilha dinâmica**. O guia inclui as opções de privacidade, calendário e compatibilidade.

## Resultado dos testes

Passaram **51 testes distintos**. Foram 36 testes regulares em compilação de desenvolvimento e otimizada, mais 15 testes separados com perfis descartáveis e componentes do Windows. Os resultados das duas compilações dos mesmos testes foram contados uma vez.

| Recurso | Verificação | Alcance |
| --- | --- | --- |
| Ícones | As 11 variantes gráficas mudaram entre as poses de repouso e movimento, preservando a transparência dos cantos. | Alguns aplicativos usam um símbolo próprio. Os demais preservam a marca em uma base animada. |
| Gaveta | Validada em 900, 1.366 e 1.920 px com escalas de 100%, 150% e 200%. O desenho nativo a 900 px e 150% colocou 3 dos 15 itens na gaveta. | A detecção do alvo e as dimensões foram testadas. O menu completo ainda precisa de uso cotidiano com uma lista extensa. |
| Monitores e jogos | Janelas de teste sem borda foram reconhecidas nos monitores físicos de 1.920 × 1.080 e 1.080 × 1.920. Ao diminuir as janelas, elas deixaram de ocupar a tela. | O exercício verificou a classificação, a seleção do monitor e a suspensão por tela. Uma partida real e a transição de foco com Alt + Tab ficam para a validação em uso. |
| Atividades | O Windows permitiu consultar as sessões de áudio. A automação reconheceu controles de resposta, aprovação e chamada em uma janela sintética sem pressioná-los. A ausência de um botão de gravação também foi reconhecida. | Sinais dependem da versão, do idioma, da janela visível e do suporte de acessibilidade do aplicativo. O teste foi feito sem conversas pessoais, chamadas ou gravações reais. |
| OBS | Servidor WebSocket local simulado com autenticação, gravação, pausa, retomada e término. | Não havia instalação do OBS Studio disponível para o teste real. |
| Agenda | Testes de repetição, exceções, cancelamento, mudança de horário, ano bissexto, fuso nomeado e UTC, exportação e releitura, vínculo, arquivo incompleto e desvinculação. | Atualização automática a partir de um .ics. O arquivo externo permanece intacto. A exportação dos eventos locais é manual. |
| Regressões | Atalhos do Windows, grupos, ilha, configurações, NoteCraft em caderno de teste, tarefas, notificações e consulta de clima. | O perfil em uso foi preservado. |
| Instalação | Extração administrativa do MSI, igualdade SHA-256 do executável extraído e do portátil, código de atualização compatível com 0.5.7 e teste do processo vigia com retorno zero. | Arquivos sem assinatura digital. Não foi executada uma atualização da instalação pessoal nem uma desinstalação. |

## Custo das animações

Cada cenário foi medido em 15 rodadas de 160 quadros com o mesmo conjunto de 15 itens em 1.920 px, tamanho de ícone de 40 px e cores habilitadas. Foram 7.200 quadros nas três configurações. A tabela mostra a mediana das medições por rodada. No percentil 95, 95% dos quadros terminaram dentro do tempo indicado na rodada.

| Configuração | Mediana do desenho | Percentil 95 | Consulta das janelas |
| --- | ---: | ---: | ---: |
| 0.5.7 | 0,498 ms | 0,639 ms | 125,7 µs |
| 0.5.8 com novos ícones | 0,657 ms | 0,977 ms | 124,8 µs |
| 0.5.8 com ícones anteriores | 0,495 ms | 0,636 ms | 126,0 µs |

Os novos desenhos custaram cerca de 0,16 ms adicionais por quadro durante o movimento. As poses são reaproveitadas em memória. Para priorizar o menor tempo de desenho, desligue **Usar os novos ícones animados** em **Configurações → Animações**.

Essa medição cobre o cálculo das posições e o desenho em memória. Não mede composição do Windows, consumo total de CPU ou memória durante horas, nem o custo de consultar aplicativos de terceiros. Os dados brutos acompanham a revisão no arquivo WindowsOS-0.5.8-Desempenho.csv.

## Conferência em uso real

- **Jogos.** Com **Suspender ao jogar** ligado, abra o jogo e mova o ponteiro até as bordas. A barra e o Dock devem permanecer recolhidos e voltar ao trocar de aplicativo. **Ocultar em todos os monitores** prevalece sobre a escolha do monitor da ilha.
- **OBS.** Configure a porta e a senha locais em **Ilha dinâmica → Gravação do OBS**. Em uma gravação iniciada por você, o relógio deve congelar durante a pausa e desaparecer ao encerrar.
- **ChatGPT e chamadas.** Ative apenas os indicadores desejados. A ilha deve mostrar um estado por vez. Comparar uma resposta em andamento com um chat parado permite confirmar se a versão instalada expõe os controles esperados. A prévia manual é independente dessa leitura.
