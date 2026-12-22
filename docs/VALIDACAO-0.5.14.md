# WindowsOS 0.5.14 · Modo Foco

Versão de teste para Windows 11 x64, compilada em 16 de dezembro de 2026. O painel usa o Microsoft Edge WebView2 Runtime. Os testes usaram pastas próprias e dados de demonstração. A versão instalada e o perfil pessoal foram preservados.

## Resultado

Passaram os 48 testes da execução padrão e quatro dos 19 testes opcionais. Os outros 15 testes opcionais não foram executados.

| Verificação | O que foi exercitado |
| --- | --- |
| Temporizador e avisos | Início duplicado, pausa, retomada, prorrogação, isolamento por perfil, níveis de foco e descarte dos avisos silenciados. |
| Studio e cartão | O WebView2 abriu o painel, alterou perfil, tempo, nível e tema, validou o limite de duração e enviou os comandos de sessão ao processo Rust. Foram conferidas capturas do painel e dos cartões com 222, 255 e 340 pixels de largura. O teste visual usa dados de sessão simulados. |
| Resumo diário | Com o relógio do teste avançado até o fim, foi contado um período de 15 minutos prorrogado para 20. O intervalo ficou fora da soma. A mudança de perfil e a troca de dia foram verificadas. |
| Ilha | A janela nativa com mídia de exemplo recebeu cliques de teste para pausar, somar cinco minutos, retomar, expandir e encerrar. A aba Prateleira continuou recebendo um arquivo de teste. |
| Área de trabalho | Janelas, cartões independentes, painéis, movimento e ocultação com sinal de jogo simulado. |
| Windows | A leitura de sessão de Foco retornou inativa no PC. O atalho de Não incomodar abre as configurações para controle manual. O aplicativo não altera o estado das notificações do sistema. |
| Pacote | A extração administrativa do MSI produziu um executável idêntico ao distribuído à parte. O produto mudou de código e manteve o código de atualização da versão 0.5.13. A compilação contém o Studio testado. |

O executável e o instalador estão sem assinatura digital. Não foi feita uma instalação sobre o perfil em uso. Não foram iniciados jogos reais, ligações, sessões de áudio ou logins. O teste do filtro de notificações usou eventos de teste. Não foi executada uma sessão completa de estudo em tempo real.

Para usar, feche a versão anterior pelo menu do Dock e escolha o instalador ou o executável. Abra **Configurações → Início → Estudo e widgets personalizados → Abrir → Foco**. O guia descreve os três níveis e os controles.
