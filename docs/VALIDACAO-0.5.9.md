# WindowsOS 0.5.9 · 14 de dezembro de 2026

A versão 0.5.8 foi a base. Os detectores de produção foram executados por um binário de testes com perfil separado, sem instalar a nova versão por cima do Dock em uso. A interface foi exercitada em testes separados.

| Cenário | Resultado |
| --- | --- |
| ChatGPT Classic em português | No chat temporário, a 0.5.8 deixou passar a geração. A correção identificou a resposta durante oito segundos e voltou ao repouso. Foram verificados o nome do executável e o botão Parar com o seletor de modo. |
| Chamada local no Edge | Dois participantes WebRTC receberam 596 pacotes de áudio cada na primeira execução. O detector identificou a chamada pelos controles da página. |
| Gravação | A página gravou e decodificou 9,24 s de áudio sintético e vídeo de 320 × 120 pixels. A ilha detectou ambos como gravação. Ainda houve interrupção breve no indicador mesmo com tolerância a duas leituras sem sinal. A duração indicada pode reiniciar. |
| Stardew Valley | A pausa foi detectada no menu em tela cheia com e sem cadastro do executável no perfil de teste. A pausa terminou ao sair. Não foram abertas partidas. |
| Galeria | As 14 imagens da referência foram carregadas e verificadas. A janela de configurações mostra uma por vez. Os exemplos são ilustrativos. |

Passaram 38 testes automáticos e 15 testes adicionais no Windows, incluindo barra, ilha, dois monitores, agenda e Dock. O teste do Dock encontrou 16 itens visíveis com ícone. Os 38 foram repetidos após o ajuste final de tolerância.

O navegador expõe sinais de acessibilidade que podem falhar ou atrasar. A indicação não garante que uma gravação esteja ativa ou encerrada. Confira no aplicativo de origem. Nenhum microfone, câmera ou contato foi usado. O teste não cobriu chamadas externas, gravação pelo microfone, OBS real, pedidos de aprovação ao vivo ou outros jogos.

O instalador e o executável não têm assinatura digital. A extração administrativa do MSI serve para comparar o executável incluído. A instalação completa e a atualização no perfil principal ainda precisam de validação.
