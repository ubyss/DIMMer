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

Ele existe porque o [OpenRGB](https://openrgb.org) às vezes mostra a RAM como apagada, mas a luz continua acesa depois de ligar o PC. A solução manual é aumentar e abaixar o brilho. O DIMMer faz isso por você.

## O que ele faz

- Acende ou apaga a luz da RAM com uma chave
- Escolhe qualquer cor pelo campo de cor, por 12 cores prontas ou pelo código hexadecimal
- Ajusta o brilho de 1 a 100%, inclusive com a roda do mouse
- Recupera a última escolha ao entrar no Windows e ao voltar da suspensão
- Mostra a cor atual no ícone da bandeja

Ele só mexe na RAM. Os outros dispositivos do OpenRGB ficam como estão. Por enquanto, a interface está só em português.

## Requisitos

- Windows 10 ou 11
- OpenRGB aberto, com o servidor SDK na porta padrão (6742)
- Memória RAM detectada pelo OpenRGB e com modo `Direct` com brilho

Testado com Kingston Fury DDR5, OpenRGB 1.1 e Windows 11. Outras memórias podem funcionar, mas não foram testadas.

## Instalação

1. Baixe o `.zip` da [versão mais recente](https://github.com/ubyss/DIMMer/releases/latest) e extraia.
2. Abra um terminal na pasta extraída e rode:

```powershell
powershell -ExecutionPolicy Bypass -File install.ps1
```

Você também pode só abrir o `dimmer.exe`, mas assim ele não inicia com o Windows. O app não tem assinatura digital, então o Windows pode mostrar um aviso.

### Compilar o código

Para compilar, você precisa do [Rust](https://rustup.rs) e das Ferramentas de Build do Visual Studio para C++ com um SDK do Windows.

```powershell
git clone https://github.com/ubyss/DIMMer
cd DIMMer
cargo build --release
powershell -ExecutionPolicy Bypass -File install.ps1
```

O script copia o app para `%USERPROFILE%\dimmer` e cria os atalhos de inicialização e do menu Iniciar. Para desinstalar, clique em **Sair** no painel e apague essa pasta e os dois atalhos `DIMMer`.

## Como funciona

1. O DIMMer se conecta ao servidor SDK do OpenRGB no seu próprio computador (`127.0.0.1:6742`). Ele não faz nenhuma outra conexão.
2. Encontra os pentes de memória e seleciona o modo `Direct`.
3. Ao entrar no Windows, ao voltar da suspensão e ao apagar a luz, envia primeiro um brilho um pouco diferente e depois o final. Isso faz o OpenRGB reenviar o comando mesmo quando acha que nada mudou.
4. Lê o estado de volta do OpenRGB para conferir se a mudança foi aceita e tenta de novo se não foi.

Logo após o login, ele espera o OpenRGB por até 3 minutos e depois repete o comando duas vezes. A RAM ainda acende por alguns instantes ao ligar o PC, antes de o Windows poder abrir qualquer app.

| Arquivo | Função |
| --- | --- |
| `src/openrgb.rs` | Cliente do SDK do OpenRGB |
| `src/painel.rs` | Layout do painel, cores, ícone e testes |
| `src/tela.rs` | Desenho por software |
| `src/main.rs` | Janela, bandeja, entrada e tarefas em segundo plano |

As preferências ficam em `dimmer.cfg` e o registro da última execução em `dimmer.log`, ao lado do app.

## Como contribuir

Contribuições são bem-vindas, principalmente testes com outras memórias e traduções da interface.

1. Para relatar um erro, abra uma issue com o modelo da RAM, a versão do OpenRGB e o conteúdo de `dimmer.log`.
2. Para uma mudança grande, abra uma issue antes, para combinarmos a ideia.
3. Faça um fork, crie uma branch e trate de um só assunto em cada pull request.
4. Rode `cargo test` e, se puder, teste em uma memória de verdade. Conte no pull request o que você testou.

Os nomes e comentários do código estão em português. Issues e pull requests podem ser em português, inglês ou chinês. Ao contribuir, você concorda que sua contribuição seja distribuída sob a mesma licença do projeto.

## Licença: uso comercial proibido

**O DIMMer não pode ser vendido nem usado comercialmente.** Ele é distribuído sob a [PolyForm Noncommercial License 1.0.0](LICENSE.md).

- **Permitido:** usar, estudar, modificar e compartilhar para fins não comerciais, mantendo a licença e o [aviso de autoria](NOTICE).
- **Proibido:** vender, incluir em produto ou serviço pago ou fazer qualquer outro uso comercial.

Este é um resumo. O que vale é o texto da licença, em inglês.

O DIMMer é um projeto independente, sem vínculo com o OpenRGB ou a Kingston.
