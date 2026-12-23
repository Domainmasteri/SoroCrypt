# SoroCrypt 0.2.0-alpha – testausohje

Käytä vain keinotekoista aineistoa. Älä säilytä tärkeitä tiedostoja tämän version varassa. Säilytä aina alkuperäiset. Testaa vain itse luotettavasta lähdekoodista rakennettuja paketteja.

## Tietokoneella

1. Aja pakettihakemistossa `sha256sum -c SHA256SUMS`. Tarkistussumma havaitsee muuttuneet tavut. Tarkista erikseen pakettien alkuperä.
2. Asenna Ubuntu 24.04:n graafisella testikoneella paketti komennolla `sudo apt install ./paketin-nimi.deb` käyttäen hakemistossa olevaa todellista nimeä. Windowsissa käytä itse rakentamaasi asennuspakettia.
3. Tee testikansio, jossa on tyhjä kansio, kaksi samannimistä tekstitiedostoa eri alikansioissa, kuva ja yli 4 MiB tiedosto. Luo yhden tiedoston holvi ja tuo kansio. Vaihda ruudukkoon, laita esikatselut päälle ja etsi tiedosto.
4. Siirrä ja nimeä kopioitu kansio uudelleen. Vie kaksi valittua tiedostoa uuteen kansioon. Tarkista, että niiden polut ja tiedostosisällöt ovat oikein ja muut tiedostot puuttuvat. Älä käytä keskeneräistä vientiä, jos hakemistossa on .incomplete-alkuinen tiedosto.
5. Lukitse, sulje ja avaa uudelleen. Testaa väärä salasana ja vain luku -tila. Tarkista automaattilukitus viiden minuutin kuluttua ja lukitus kesken viennin.
6. Muunna uuteen lohkokansioon. Avaa sen jälkeen juuri luotu kansio ja muunna se uudeksi yksittäiseksi holviksi. Vaihda tämän kopion salasana ja tarkista eheys. Kokeile vanhaa salasanaa molemmissa kopioissa. Sen tulee toimia alkuperäisessä.
7. Testaa tarvittaessa myös julkinen vertailuholvi. Pura projektin juuressa `xxd -r -p tests/v1.hex > fixture.soro` uuteen tiedostoon. Testisalasana on `fixture only`. Hakemistosta test pitää löytyä ä.txt, jonka sisältö on `päivää 🌲`.

## OnePlus

1. Siirrä tarkistettu APK ja tietokoneella tehty testiholvi USB:llä puhelimeen. Asenna APK tiedostonhallinnasta ja poista tarvittaessa asennuslupa kokeilun jälkeen. Debug- ja release-allekirjoitukset eroavat. Sovelluksen poistaminen hävittää paikalliskopiot, joten vie testikopiot ennen version vaihtoa.
2. Valitse Tiedosto tai Kansio, sitten holvi tai lohkokansion juuri. Sovellus kopioi salatun aineiston yksityiseen tallennustilaan. Valitse ilmestynyt paikalliskopio, avaa salasanalla ja tarkista eheys. Testaa myös vertailuholvi.
3. Luo uusi holvi puhelimessa. Tuo tiedostoja sekä kansio järjestelmän valitsimesta. Avaa alikansio, kokeile hakua, ruudukkoa, monivalintaa ja valittujen vientiä. Valitse kohteeksi tyhjä testikansio. Tarkista, ettei tuloskansiossa ole INCOMPLETE-alkuista tiedostoa.
4. Kokeile näytön lukitusta, sovelluksenvaihtajaa ja palaamista sovellukseen. Tarkista, etteivät nimet tai kuvat näy viimeksi käytetyissä sovelluksissa. Kokeile viiden minuutin lukitusta ilman kosketuksia.
5. Muunna holvi toiseksi paikalliseksi kopioksi, lukitse, avaa uusi kopio ja vaihda sen salasana. Valitse Tallenna salattu kopio ja siirrä tuloksena saadun uuden hakemiston sisältö tietokoneelle. Muutokset eivät päivity alkuperäiseen ulkoiseen holviin automaattisesti.
6. Avaa puhelimen kopio tietokoneessa ja tarkista eheys. Vie kaikki ja vertaa tiedostoja alkuperäisiin esimerkiksi komennolla `diff -r lähde palautettu`. Kirjaa Android- ja OxygenOS-versiot, käytetty tallennuspalvelu ja testin tulos. Älä liitä salasanoja tai oikeita tiedostoja raporttiin.
