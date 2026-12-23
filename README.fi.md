# SoroCrypt

**Kehitysversio 0.1.0-alpha.** Rust-käännöstä ja työpöytäsovellusta ei ole vielä varmennettu. Käytä vain keinotekoista testiaineistoa. Pidä alkuperäiset tallessa.

SoroCrypt käsittelee tiedostot paikallisesti. Sovellus ei tarvitse tiliä, palvelinta tai verkkoyhteyttä käytön aikana. Kielet ovat saksa, suomi, espanja, ruotsi ja englanti. [Käännöksiin ja kehitykseen osallistuminen](CONTRIBUTING.md).

## Rakentaminen Ubuntu 24.04 -palvelimella

GitHub Actions -työnkulut on poistettu. Aja seuraavat komennot omalla käyttäjätunnuksellasi SoroCrypt-hakemistossa. Ensimmäinen komento asentaa molempien projektien työkalut, pyytää sudo-oikeuksia paketteihin ja kysyy Android-lisenssien hyväksyntää. Asennuksen voi ajaa uudelleen. Ympäristö tallentuu tiedostoon `~/.config/sorola/build-env.sh`, jonka skripti ottaa käyttöön uusissa Bash-istunnoissa.

```bash
bash scripts/install-server.sh
bash scripts/install-server.sh --check
bash scripts/build-server.sh cli
bash scripts/build-server.sh desktop
```

Rakennusskriptit lataavat ympäristön itse. Työpöytäkomento tuottaa Linux-ohjelman ilman asennuspakettia. Android-sovellusmoduuli puuttuu vielä. Palvelinajot eivät sisällä kaikkia aiempia alusta- ja turvallisuustarkistuksia.

## Kokeile komentorivillä

Asenna ajantasainen vakaa Rust ja käännä projektin juuressa. Ensimmäinen käännös tarvitsee verkkoyhteyden riippuvuuksia varten.

```sh
cargo test --workspace --release
cargo build --release -p sorocrypt
./target/release/sorocrypt --lang fi --help
```

[Esimerkkiajo](README.md#build-and-try) luo testikansion, muuntaa holvin molempiin suuntiin, vaihtaa salasanan ja vertaa palautetut tiedostot alkuperäisiin. Anna salasana vain ohjelman kysyessä sitä. Jokainen komento avaa holvin uudestaan. Salasanaa ei voi palauttaa. Salasanan vaihto koskee vain käsiteltävää kopiota.

## Työpöytäsovellus

Asenna [Tauri 2:n järjestelmäriippuvuudet](https://v2.tauri.app/start/prerequisites/), Node 22, npm ja Python 3. Suorita projektin juuressa seuraavat komennot.

```sh
cd apps/desktop
npm install
npm start
```

1. Valitse kieli ja **Luo holvi**. Anna uusi polku nimineen, esimerkiksi omaan testihakemistoosi päättyvä polku `koe.soro`. Valitse yksi tiedosto tai kansioon tallennettavat lohkot ja anna pitkä, yksilöllinen salasana kahdesti.
2. Valitse **Tuo tiedosto tai kansio**. Valitse olemassa oleva holvi ja testikansio. Samannimisiä kohteita ei korvata.
3. Tarkista tiedostolista ja suorita **Tarkista eheys**. Listaus tarkistaa vain hakemiston.
4. Valitse **Muunna kopio**. Anna uusi kohde ja valitse toinen tallennustapa. Lohkokansio ei käynnistä pilvisynkronointia.
5. Valitse **Vie kaikki** ja anna uuden kansion polku. Viedyt tiedostot ovat salaamattomia. Tarkista tiedostojen sisältö.

Käytä omassa hallinnassasi olevia paikallisia hakemistoja. Keskeytynyt vienti voi jättää osittaisia tiedostoja. Älä poista lähdettä. Katso [turvarajoitukset](SECURITY.md) ja [jatkosuunnitelma](ROADMAP.md).

Androidin allekirjoitusohje on [Android-hakemistossa](apps/android/README.md). Sovellusmoduuli puuttuu vielä.
