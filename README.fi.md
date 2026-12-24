# SoroCrypt

**Kehitysversio 0.3.1-alpha.** Ohjelmistoa ei ole auditoitu. Käytä vain keinotekoista testiaineistoa. Pidä alkuperäiset tallessa.

SoroCrypt käsittelee tiedostot paikallisesti. Sovellus ei tarvitse tiliä, palvelinta tai verkkoyhteyttä käytön aikana. Kielet ovat saksa, suomi, espanja, ruotsi ja englanti. [Käännöksiin ja kehitykseen osallistuminen](CONTRIBUTING.md).

## PDF-lukija ja tekstieditori

Napauta tiedostoa Androidissa tai kaksoisnapsauta sitä työpöydällä. PDF-lukijan kokoraja on 16 MiB. Voit muokata UTF-8-muotoisia TXT-, MD-, LOG- ja CSV-tiedostoja (enintään 1 MiB) ja tallentaa ne suoraan holviin. Tallenna ennen lukitusta, sillä lukitus hävittää luonnoksen. [Katso testausohje](docs/TESTAUSOHJE.md).

## Rakentaminen Ubuntu 24.04 -palvelimella

GitHub Actions -työnkulut on poistettu. Aja seuraavat komennot omalla käyttäjätunnuksellasi SoroCrypt-hakemistossa. Ensimmäinen komento asentaa molempien projektien työkalut, pyytää sudo-oikeuksia paketteihin ja kysyy Android-lisenssien hyväksyntää. Asennuksen voi ajaa uudelleen. Ympäristö tallentuu tiedostoon `~/.config/sorola/build-env.sh`, jonka skripti ottaa käyttöön uusissa Bash-istunnoissa.

```bash
bash scripts/install-server.sh
bash scripts/install-server.sh --check
bash scripts/fetch-server.sh
bash scripts/build-server.sh cli
bash scripts/build-server.sh desktop
bash scripts/build-server.sh android-debug
```

Rakennusskriptit lataavat ympäristön itse. Valmiit paketit ja tarkistussummat kerätään hakemistoon `artifacts/0.3.1-alpha/`. Komento `all` ohittaa release-allekirjoituksen. Windowsissa käytä `scripts/build-windows.ps1`-skriptiä Visual Studion x64-kehitysympäristössä. Palvelinajot eivät sisällä kaikkia aiempia alusta- ja turvallisuustarkistuksia.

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

1. Valitse kieli, **Luo holvi**, tallennuskansio ja nimi. Valitse yksi tiedosto tai lohkokansio. Luo pitkä yksilöllinen salasana ja säilytä se turvallisesti.
2. Tuo tiedostoja tai kansio avoimeen hakemistoon. Selaa sisältöä, valitse tiedostoja ja vie ne uuteen kansioon. Viedyt tiedostot ovat salaamattomia. Tarkista tulos ennen käyttöä.
3. **Muunna kopio** jättää alkuperäisen holvin auki. Lukitse ja avaa uusi kopio erikseen. Tarkista eheys. Salasanan vaihtaminen koskee vain käsiteltävää kopiota.
4. Lukitse painikkeella tai Ctrl+L. Oletusaika on viisi minuuttia. Lukitus pyytää käynnissä olevan toiminnon keskeytystä. Jo tallennetut muutokset jäävät voimaan.
5. Jos sallit viimeisimpien holvien ja suosikkien tallennuksen, polut tallentuvat paikallisesti salaamattomina. Poista suostumus asetuksista tyhjentääksesi luettelot.

[Android ja OnePlus vaiheittain](docs/TESTAUSOHJE.md) · [Androidin rakentaminen ja allekirjoitus](apps/android/README.md) · [Turvarajoitukset](SECURITY.md)

## Version 0.3 kokeilu

Käyttöliittymistä luodut uudet holvit käyttävät kokeellista SORO0002-muotoa. Vanha holvi pysyy vanhassa muodossa. Valitse salasana, 32 tavun satunnainen avaintiedosto, molemmat yhdessä tai jompikumpi. TAI-holviin annetaan vain yksi tunniste kerrallaan. Säilytä avain erillään ja varmuuskopioi se. Vaihda avaustapaa luomalla uusi holvi uusilla tunnisteilla. Avaa ja tarkista uusi kopio erikseen.

Androidin ulkoiseen kansioon tallentaminen tekee uuden salatun version jokaisen muutoksen jälkeen. Se voi kuluttaa paljon levytilaa. Paikallinen työkopio säilyy puhelimessa. Tarkista [testausohje](docs/TESTAUSOHJE.md) ja [alustakohtainen tilanne](docs/PLATFORM_SUPPORT.md) ennen kokeilua.
