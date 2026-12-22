# WindowsOS 0.5.10 · 16 de dezembro de 2026

Versão para Windows 11 x64. O Dock 0.5.7 que estava em uso e seu perfil foram preservados. A versão 0.5.10 reúne as mudanças da 0.5.9, acrescenta widgets opcionais na área de trabalho e separa a leitura dos aplicativos de ligação da leitura do navegador.

## Resultados desta versão

Foram 42 testes automáticos, 16 testes adicionais em perfis separados e uma execução com o detector de produção e o Edge. Todos passaram. As contagens abaixo descrevem partes dessa mesma bateria de testes.

| Área | O que foi verificado |
| --- | --- |
| Distribuição dos widgets | 127 combinações não vazias, quatro áreas de trabalho de teste, três posições e escalas entre 100% e 200%. Os cartões couberam na área útil sem sobreposição. |
| Janela no Windows | Seleção dos sete cartões, áreas clicáveis, abertura dos respectivos painéis, configuração, arraste do conjunto, posição salva, tamanho compacto, alinhamento e encerramento. A janela foi criada sem tomar o foco e sem ficar sempre acima das outras. A nota e a seleção lateral foram preservadas. |
| Dois monitores | O Windows informou 1920 × 1080 e 1080 × 1920. Com o sinal de jogo simulado, os widgets sumiram na tela do jogo, permaneceram visíveis na outra e sumiram em ambas com a opção correspondente. Voltaram ao simular a saída. |
| Desempenho | 60 verificações consecutivas dos widgets sem alterações levaram cerca de 0,77 ms no total, em modo de teste. A medição exclui a renderização inicial e as consultas de rede. Não mede o uso contínuo de CPU ou memória do aplicativo inteiro. |
| Outros recursos | Dock com 15 itens visíveis, todos com ícone. Testes de gaveta, grupos, agenda, repetição, arquivo de calendário, clima, NoteCraft, configurações, avisos, painel e ilha concluídos. A galeria original cobre os 14 estados. |
| Prévia | A imagem Widgets.png foi renderizada pelo programa. A previsão, a nota, a foto e as tarefas são dados de demonstração. A consulta online do clima foi testada separadamente. |

## Chamada e gravações locais

A leitura dos controles do WhatsApp em segundo plano chegou a levar 7,8 segundos. Isso interrompia o indicador mesmo com o controle de chamada ou gravação visível no navegador. A nova consulta a aplicativos de ligação roda à parte, com uma verificação por vez, e considera a janela em foco, um aplicativo com captura ativa ou uma janela já confirmada. A ilha também tenta reler a mesma janela do navegador após uma falha breve.

Na última rodada, a página local no Edge conectou dois participantes WebRTC no mesmo computador. Cada um recebeu 596 pacotes de áudio. A página gravou e decodificou 9,24 s de tom gerado e um vídeo de 320 × 120 com som sintético. Não houve acesso ao microfone, câmera ou alto-falantes nem ligações para contatos. A guia foi fechada ao terminar.

| Tempo desde o início do detector | Estado registrado |
| --- | --- |
| 0,00 s | Repouso |
| 12,02 s | Ligação · Web |
| 26,04 s | Repouso |
| 27,04 s | Gravando, etapa de áudio |
| 38,07 s | Repouso |
| 40,07 s | Gravando, etapa de vídeo |
| 51,09 s até 72,12 s | Repouso |

Não houve interrupção durante as três atividades na rodada final. Os tempos do detector incluem a tolerância de saída e podem diferir da duração dos arquivos. A ilha usa o mesmo indicador para áudio e vídeo. A identificação depende dos controles acessíveis. Os resultados vieram dos registros do detector em um binário de testes, com a interface exercitada separadamente. Confira o aplicativo de origem antes de considerar uma gravação encerrada.

## Alcance dos testes

O ChatGPT Classic e o menu em tela cheia de Stardew Valley foram testados na rodada de 14 de dezembro, documentada em VALIDACAO-0.5.9.md. Não houve nova sessão nesses aplicativos para a 0.5.10. Ficam sem validação uma partida em andamento, chamadas a terceiros, microfone e câmera reais, OBS real e a atualização por cima do perfil principal.

## Pacotes

O executável otimizado e o instalador MSI são da versão 0.5.10 e estão sem assinatura digital. A extração administrativa do MSI terminou com código 0. O executável extraído é idêntico ao portátil. Foi conferida a continuidade do código de atualização em relação à 0.5.9. O processo auxiliar de proteção iniciou e saiu com código 0 em modo de teste.

SHA-256 do executável `7e5d69f5b7563401ac4720d5bcff6aee10023e0a2166ac1aaf219a0231de6f02`.
