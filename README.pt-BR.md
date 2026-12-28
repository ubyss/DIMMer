<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/icon-dark.svg">
  <img src="docs/icon-light.svg" width="112" alt="DIMMer">
</picture>

# DIMMer

Apague, regule ou mude a cor da luz da sua memória RAM pela bandeja do Windows.

[English](README.md) · **Português** · [简体中文](README.zh-CN.md)

<img src="docs/panel-on.png" width="508" alt="Painel do DIMMer em forma de pente de memória, com campo de cor, cores prontas e controle de brilho">

</div>

O DIMMer é um pequeno app para Windows, feito em Rust, que lembra como você quer a luz da RAM e aplica isso de novo toda vez que você entra no Windows.

O DIMMer fala direto com a memória, pelo driver [PawnIO](https://pawnio.eu). Ele não precisa do OpenRGB nem de outro app de iluminação.

## O que ele faz

- Acende ou apaga a luz da RAM com uma chave
- Escolhe qualquer cor pelo campo de cor, por 12 cores prontas ou pelo código hexadecimal
- Ajusta o brilho de 1 a 100%, inclusive com a roda do mouse
- Recupera a última escolha ao entrar no Windows e ao voltar da suspensão
- Mostra a cor atual no ícone da bandeja

Ele só mexe na RAM. Por enquanto, a interface está só em português.

## Requisitos

- Windows 10 ou 11
- Placa-mãe AMD com o SMBus padrão do chipset (testado em X870)
- Driver [PawnIO](https://pawnio.eu) instalado
- Memória Kingston Fury DDR5 RGB, sem outra marca misturada

Testado com Kingston Fury DDR5 (KF552C40-32), ASRock X870 Pro-A WiFi e Windows 11. As versões até a 0.3 funcionavam pelo OpenRGB e aceitavam as memórias que ele aceita.

## Instalação

1. Baixe o `.zip` da [versão mais recente](https://github.com/ubyss/DIMMer/releases/latest) e extraia.
2. Abra um terminal na pasta extraída e rode:

```powershell
powershell -ExecutionPolicy Bypass -File install.ps1
```

O Windows pede permissão de administrador, porque o PawnIO só aceita administradores. O app não tem assinatura digital, então o Windows pode mostrar um aviso.

### Compilar o código

Para compilar, você precisa do [Rust](https://rustup.rs) e das Ferramentas de Build do Visual Studio para C++ com um SDK do Windows. Copie também o `SmbusPIIX4.bin` dos [módulos do PawnIO](https://github.com/namazso/PawnIO.Modules/releases) para o lado do `install.ps1`.

```powershell
git clone https://github.com/ubyss/DIMMer
cd DIMMer
cargo build --release
powershell -ExecutionPolicy Bypass -File install.ps1
```

O script copia o app para `C:\Program Files\DIMMer`, cria o atalho do menu Iniciar e uma tarefa `DIMMer` no Agendador de Tarefas, que abre o app quando você entra no Windows. Para desinstalar, clique em **Sair** no painel e apague essa pasta, a tarefa e o atalho.

## Como funciona

1. O DIMMer confere na tabela SMBIOS se toda a memória é Kingston DDR5. Ele não faz nenhuma conexão de rede.
2. Carrega o módulo assinado `SmbusPIIX4.bin` no PawnIO e procura no SMBus o controlador de luz Fury de cada pente.
3. Envia a cor e o brilho. Ao entrar no Windows, ao voltar da suspensão e a cada escolha final, envia tudo de novo, sem supor o que a memória está mostrando.
4. Lê o modo e o brilho de volta da memória para conferir se a mudança foi aceita e tenta de novo se não foi.

Logo após o login, ele insiste por até 3 minutos e depois repete o comando duas vezes. A RAM ainda acende por alguns instantes ao ligar o PC, antes de o Windows poder abrir qualquer app.

| Arquivo | Função |
| --- | --- |
| `src/ram.rs` | Protocolo de luz da Kingston Fury DDR5 e testes |
| `src/pawnio.rs` | Acesso ao SMBus pelo PawnIO |
| `src/painel.rs` | Layout do painel, cores, ícone e testes |
| `src/tela.rs` | Desenho por software |
| `src/main.rs` | Janela, bandeja, entrada e tarefas em segundo plano |

As preferências ficam em `dimmer.cfg` e o registro da última execução em `dimmer.log`, ao lado do app.

## Como contribuir

Contribuições são bem-vindas, principalmente testes com outras memórias e traduções da interface.

1. Para relatar um erro, abra uma issue com os modelos da RAM e da placa-mãe e o conteúdo de `dimmer.log`.
2. Para uma mudança grande, abra uma issue antes, para combinarmos a ideia.
3. Faça um fork, crie uma branch e trate de um só assunto em cada pull request.
4. Rode `cargo test` e, se puder, teste em uma memória de verdade. Conte no pull request o que você testou.

Os nomes e comentários do código estão em português. Issues e pull requests podem ser em português, inglês ou chinês. Ao contribuir, você concorda que sua contribuição seja distribuída sob a mesma licença do projeto.

## Licença: uso comercial proibido

**O DIMMer não pode ser vendido nem usado comercialmente.** Ele é distribuído sob a [PolyForm Noncommercial License 1.0.0](LICENSE.md).

- **Permitido:** usar, estudar, modificar e compartilhar para fins não comerciais, mantendo a licença e o [aviso de autoria](NOTICE).
- **Proibido:** vender, incluir em produto ou serviço pago ou fazer qualquer outro uso comercial.

Este é um resumo. O que vale é o texto da licença, em inglês.

O DIMMer é um projeto independente, sem vínculo com a Kingston, o PawnIO ou o OpenRGB.
