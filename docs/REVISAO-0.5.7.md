# WindowsOS 0.5.7 • revisão de 13 de dezembro de 2026

**Conclusão.** A 0.5.7 está pronta para teste no Windows 11 x64. O problema mais fácil de reproduzir era o corte dos ícones nas pontas quando o Dock crescia. Também havia atalhos para versões antigas e para um processo auxiliar. A versão aberta foi preservada. A análise usou o código do WindowsOS em ArcDockWin e a 0.5.6 como base. Os protótipos Notch 11 e as ilustrações anteriores serviram de referência.

## Onde procurar um aplicativo ausente

1. Em **Configurações → Dock → Verificar atalhos e recarregar o Dock**, clique em **Verificar**. A contagem indica quantos atalhos estão disponíveis, repetidos, dentro de grupos ou com caminho indisponível. A tela mostra até seis caminhos para investigar.
2. Se o aplicativo estiver em um grupo, abra **Grupos do Dock** pelo botão direito. Ao remover o grupo, os membros fixados voltam à barra.
3. Se mudou de pasta, use **Adicionar aplicativo ou atalho → Escolher…**. Para preservar o perfil de um navegador, escolha o atalho .lnk original. Se o programa estiver em outro disco, reconecte a unidade e clique em **Verificar**.
4. Um aplicativo instalado pode aparecer no lançador sem aparecer no Dock. O Dock reúne os fixados, as janelas de uso normal, pastas e grupos. Serviços em segundo plano e ícones que só ficam na bandeja precisam ser fixados para permanecer nele.

### O que aconteceu no perfil analisado

| Evidência | Resultado na 0.5.7 |
| --- | --- |
| Discord em três pastas de versões, duas já ausentes | O Dock reconheceu um único Discord e usou o iniciador estável. Pode procurar a versão numérica mais recente com executável válido em instalações compatíveis. |
| Steam fixado pelo steamwebhelper.exe | O Dock encontrou o steam.exe da mesma instalação. A regra vale apenas para a estrutura conhecida do Steam. |
| Foundry Virtual Tabletop em dois caminhos | A cópia válida apareceu. O caminho antigo permanece disponível para diagnóstico, preservando a possibilidade de um disco desconectado. |
| Caminho curto do Windows e nome de pasta completo | Um teste real com .lnk reproduziu a diferença. A comparação passou a reconhecer os dois formatos. Atalhos com parâmetros próprios continuam separados. |
| Janelas sem título ou com proprietário e aplicativos da Store | O Dock respeita a indicação explícita do Windows para mostrar a janela e procura o identificador do aplicativo hospedado. Janelas ocultas pelo sistema e utilitários continuam filtrados. |

Na cópia de **16 entradas de aplicativos**, foram exibidos **13 aplicativos distintos e o botão Iniciar**. Todos os 14 itens tinham ícone. A 0.5.6 também mostrava 14 itens nesse cenário, com o auxiliar do Steam e um caminho antigo do Discord. A melhoria inclui corrigir o destino e impedir o corte visual. A verificação conferiu a identificação e o carregamento do ícone. Não abriu todos os programas, nem alterou os atalhos do perfil original.

## Desempenho medido

Em 1.366 pixels de largura, escala de 150%, zoom ativo e ponteiro centralizado, a disposição antiga deixava itens total ou parcialmente fora do monitor.

| Itens simulados | Cortados na 0.5.6 | Cortados na 0.5.7 |
| ---: | ---: | ---: |
| 16 | 2 | 0 |
| 32 | 18 | 0 |
| 64 | 50 | 0 |

O novo cálculo reserva espaço para o zoom, reduz proporcionalmente os itens e usa a mesma escala na área de clique. A regressão também cobre outras larguras, escalas e posições do mouse até 120 itens. Listas muito grandes ainda podem deixar os ícones pequenos.

| Operação | 0.5.6 | 0.5.7 |
| --- | ---: | ---: |
| Desenho do Dock, mediana | 0,981 ms | 0,553 ms |
| Desenho do Dock, percentil 95 | 1,130 ms | 0,659 ms |
| Atualização da lista de janelas | 119,8 µs | 117,6 µs |
| Cálculo da posição de 64 ícones | 538 ns | 274 ns |
| Consulta da sessão de mídia com capa em memória | 798 ns | 79 ns |

**O desenho levou 43,7% menos tempo.** A enumeração de janelas mudou pouco. Os ganhos vieram sobretudo do desenho, do cálculo das posições e do compartilhamento da capa de mídia. Também foram reduzidas as consultas repetidas às configurações e as atualizações redundantes da barra.

Foram cinco rodadas alternadas por versão, com compilação otimizada, no mesmo PC. Cada rodada desenhou 160 quadros com 14 itens em 1.920 pixels e mediu 100 atualizações de janelas e 20 mil consultas de mídia e de posicionamento por tamanho. A tabela mostra a mediana dos resultados por rodada. O percentil 95 é o tempo dentro do qual terminaram 95% dos quadros da rodada. Os dados por rodada estão em **WindowsOS-0.5.7-Desempenho.csv**. O teste usa a rotina de desenho em memória durante o movimento. Ficam fora dessa medição o compositor do Windows, a latência física do mouse e o uso total da CPU.

**Aplicativo em uso.** Em 45,5 segundos, o processo principal da 0.5.6 usou em média 0,17% da CPU total em 16 processadores lógicos. A memória residente média foi de 94,0 MiB, com pico de 95,1 MiB. A memória privada passou de 36,74 para 36,83 MiB. No início e no fim havia 853 identificadores abertos, 55 objetos GDI, 47 objetos USER e 16 threads. O segundo processo era o vigia de recuperação. Uma janela curta de observação não exclui vazamentos. A 0.5.7 foi avaliada em testes isolados, sem assumir a área de trabalho. O consumo total da nova versão ainda precisa de medição prolongada.

## Pedidos anteriores e situação atual

| Pedido | O que existe e o que mudou | Limite ou próximo teste |
| --- | --- | --- |
| WindowsOS, barra superior e preferências | Marca WindowsOS, barra modular, lançador e 12 páginas de configurações. A restauração de preferências reaplica as telas e o movimento. | A pasta interna ArcDockWin preserva compatibilidade. O backup de preferências não inclui arquivos, notas, agenda, jogos ou vínculos locais. |
| Central de Controle | Wi-Fi, Bluetooth, mídia, energia, áudio, aparência e brilho quando disponível. Há oito atalhos opcionais do sistema com seleção e ordem editáveis. | Alguns atalhos abrem a página correspondente no Windows. Não há editor de comandos arbitrários. |
| Dock, clique e animações | Ajuste por monitor, grupos, pastas, seleção ligada ao aplicativo durante a atualização e animação opcional de 300 ms ao clicar. **Reduzir movimento** desativa a animação. | Foram preservadas as marcas e os ícones .ico personalizados. A substituição completa por desenhos animados continua pendente. |
| Ilha compacta e expandida | Uma atividade por vez. Avisos temporários têm prioridade sobre OBS, estudo, mídia em reprodução e bateria do PC. Ao passar o mouse aparecem controles. A expansão ligada à barra mantém música e calendário em **Início** e **Prateleira** em aba própria. | Mídia, bateria e acessórios dependem das informações fornecidas ao Windows. As referências visuais orientam a interface. Não foi certificada equivalência a todos os recursos do macOS. |
| Arquivos | A prateleira guarda arquivos, links e texto. Arquivos também podem ser arrastados para copiar pelo Explorador. Pastas e pilhas permanecem no Dock. | O arraste de saída foi verificado pela lógica de seleção. Falta testar a cópia ponta a ponta para diferentes destinos. Não há gerenciador próprio com todas as abas do protótipo antigo. |
| Calendário | Criar e editar compromissos locais, importar .ics, editar a cópia local e avisar eventos com horário. Compromissos já passados no mesmo dia deixam de ocupar os próximos horários. | Sem sincronização bidirecional, expansão de recorrências ou conversão de fuso. |
| Avisos e gravações | Energia, acessórios, rede, Bluetooth, volume, agenda e notificações de apps mediante autorização. OBS Studio tem integração WebSocket local com estado de gravação e pausa. | A consulta de notificações foi autorizada pelo Windows. O OBS foi testado com servidor simulado. **ChatGPT, chamadas e gravação genérica de áudio ainda são prévias** no menu da ilha. |
| Jogos e telas | Suspensão por tela cheia, cadastro de jogos em janela e escolha de monitor. A opção **Ocultar em todos os monitores** prevalece. Avisos antigos são descartados durante a suspensão. | Falta testar partida real, troca de tela e retorno com dois monitores físicos. |
| Widgets e estudo | Agenda, tarefas em três colunas, notas, modo estudo, baterias, foto e clima. Temporizador de 25 e 5 minutos, pausa e retomada. Nota rápida e de estudo independentes. | Cada campo salva até 1.000 caracteres. O temporizador termina ao sair do aplicativo. |
| NoteCraft | Teste com o executável local e um caderno descartável criou duas páginas e conferiu os textos. Em **Configurações → Geral → Modo estudo · NoteCraft**, selecione notecraft-cli.exe e uma seção. O envio é manual. | Sem sincronização automática. O texto pode ficar visível nos argumentos do processo durante o envio. Uma falha na segunda etapa pode deixar uma página vazia. A nota local é preservada. |
| Distribuição | Executável, ZIP portátil e MSI por usuário. O executável extraído do MSI tem o mesmo SHA-256 do portátil. O teste de carregamento do vigia retornou zero. | Pacotes sem assinatura digital. O MSI foi extraído para conferência. A atualização sobre uma instalação em uso e a desinstalação ainda precisam de teste. O canal de atualização automática não foi configurado. |

## Empacotamento

O gerador antigo ainda declarava ArcDockWin 0.5.2. Agora os dois comandos usam o mesmo gerador do WindowsOS e conferem a versão do projeto. Os dois instaladores gerados no teste registraram WindowsOS 0.5.7, com o mesmo identificador de atualização da 0.5.6 e um identificador de produto novo. O fluxo de publicação passou a usar a marca WindowsOS no ZIP e a executar testes antes de preparar o rascunho. O nome interno arcdockwin.exe permanece compatível com o atualizador. A automação remota não foi executada. Nenhum pacote foi publicado.

## Verificação e prioridades

**39 testes passaram.** Foram 29 testes regulares e 10 executados separadamente, incluindo interface, agenda, agrupamento, NoteCraft, clima e diagnóstico. A interface foi exercitada em duas larguras. Os dados de teste ficaram em perfis isolados. As principais mudanças estão nos módulos apps, pins, dockgroups, render, main, config, media, calendar, island, game, widgets, notecraft e settings.

1. **Confiabilidade do Dock.** Adicionar uma lista por aplicativo com o motivo da ausência, botão para localizar um novo caminho e regras opcionais para perfis de navegador e aplicativos web. Oferecer uma gaveta de excedentes a partir de um tamanho mínimo de ícone.
2. **Validação antes de distribuir.** Medir CPU, memória, objetos gráficos e latência durante várias horas na 0.5.7. Incluir jogo, suspensão, dois monitores, OBS real e atualização a partir da 0.5.6. Assinar os pacotes antes de ampliar a distribuição.
3. **Ilha e produtividade.** Conectar chamadas, áudio e ChatGPT apenas a fontes de atividade confiáveis. Abrir um aplicativo não prova que há uma ligação, gravação ou resposta em andamento. Priorizar histórico de estudo, recorrências no calendário e envio privado ao NoteCraft.
4. **Acabamento.** Criar um conjunto opcional de ícones animados e revisar a legibilidade dos controles em escala alta, respeitando a redução de movimento.
