# WindowsOS 0.5.11 · 16 de dezembro de 2026

A compilação x64 inclui o Studio, que usa o WebView2 Runtime do Windows. Os testes usaram perfis separados. A cópia portátil 0.5.10 em execução e os arquivos pessoais permaneceram no lugar.

| Área | Resultado |
| --- | --- |
| Testes automáticos | 43 passaram. Dos 18 testes que exigem condições específicas, foram executados os cinco abaixo. |
| Studio | O binário de testes extraiu e iniciou o módulo incluído. A interface executou a criação do perfil Inglês, verificou a separação de um link, importou uma lista, fixou um cartão, recusou endereços locais, scripts e campos extras e enviou comandos de início, pausa e encerramento ao processo Rust. |
| NoteCraft | A CLI instalada criou um caderno, uma seção e uma página em português em uma pasta temporária. O teste leu o conteúdo da página e conferiu também o envio convencional para outra seção. |
| Área de trabalho | A janela original e os sete cartões separados foram criados. O teste conferiu movimento, gravação da posição, ocultação via sinal de jogo simulado, retomada, abertura dos painéis e troca automática entre duas fotos locais após cinco segundos. |
| Tarefas | O teste de arraste entre colunas conferiu a persistência da nova etapa. |
| Clima | A consulta real ao Open-Meteo retornou a temperatura atual, quatro horas de previsão e sete dias para São Paulo. |

Em verificações complementares, o WebView2 incorporado carregou a página HTTPS example.org. Os seis exemplos passaram pelas funções de validação, exportação e prévia do editor. As imagens do Studio usam conteúdo de demonstração.

O teste do instalador verificou a versão e os identificadores de atualização e extraiu o MSI em uma pasta de teste. O executável extraído e o portátil têm o mesmo SHA-256. O instalador e o executável estão sem assinatura digital. O processo auxiliar de proteção retornou código 0.

Não foram executados uma atualização sobre o perfil em uso, uma partida real, login em sites, reprodução no Spotify ou envio de mensagens ao ChatGPT. O aplicativo abre os atalhos. A edição de páginas existentes é feita no NoteCraft. A validação de um site simples não garante o funcionamento de todos os sites.

## Compilar a partir do código

Use Windows 11 x64, Rust com Cargo, PowerShell 7, .NET Framework 4.8 com o compilador C# e Python 3.11 x64 para gerar o MSI. Rode `cargo build --release --locked`. O build.rs chama studio/build.ps1 para compilar a interface. O script baixa o SDK WebView2 1.0.2903.40 do NuGet e compara seu SHA-256. Para reutilizar uma cópia local, coloque o pacote em target/studio/webview.zip. No computador de destino, a interface usa o WebView2 Runtime.

O instalador pode ser criado com `python packaging/build_windowsos_msi.py target/release/arcdockwin.exe WindowsOS-0.5.11.msi`. O arquivo de saída precisa ter nome livre.
