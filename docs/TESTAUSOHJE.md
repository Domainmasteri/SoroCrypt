# SoroCrypt 0.3.1-alpha – testausohje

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

## Päivitys ja OnePlus-testi 0.3.1

1. Vie ensin vanhat testiholvit ulos ja tarkista niiden avaaminen. Asenna edellisen kanssa samalla avaimella allekirjoitettu APK päivityksenä. Jos puhelimessa on 0.2- tai 0.3.0-debug, käytä 0.3.1-debugia. Älä poista sovellusta päivitysongelman ratkaisemiseksi. Asennuksen poistaminen hävittää sisäiset holvit.
2. Avaa vanha SORO0001-holvi. Valitse kolmen pisteen valikosta holvin tiedot ja varmista muoto. Muunna tallennustapaa ja varmista, että formaattiversio säilyy.
3. Luo uusi holvi ja valitse ulkoinen testikansio. Lisää pluspainikkeella kansioita ja kuvia. Tarkista, että uusi salattu versio ilmestyy valittuun kansioon. Avaa viimeisin versio erikseen. Irrota vain erillinen testimuisti käytöstä tallennusten välissä, tee uusi muutos, tarkista virhe ja avaa paikalliskopio uudelleen. Valitse kohde uudestaan ja tarkista uusi versio. Testaa myös tallennusluvan poistuminen. Älä käytä sukupolvea, jossa on INCOMPLETE-merkintä.
4. Paina pitkään tiedostoa ja valitse lisäksi kansio. Siirrä uuteen alikansioon. Kopioi samat kohteet ja testaa nimiristiriidan kaikki valinnat. Yritä siirtää kansio itsensä alle. Hae ääkkösillä kaikilla kolmella hakualueella. Tarkista osumien valinta, vienti ja sisältävän kansion avaaminen.
5. Ota esikatselut käyttöön valikosta. Testaa ruudukko ja lista, suuri JPEG, PNG, WebP ja teksti. Avaa kuva, zoomaa kahdella sormella ja pyyhkäise peruskoossa. Vaihda nopeasti kansiota, lukitse holvi ja varmista, ettei vanhoja kuvia jää näkyviin. Tarkista kierto, suuri tekstikoko, TalkBack ja molemmat teemat.
6. Ota pelkän salasanan holvissa käyttöön biometrinen avaus, jos laite tarjoaa sitä. Syötä salasana uudelleen ja hyväksy järjestelmän pyyntö. Testaa peruutus ja avaus. Vaihda salasana, tarkista vanhan pika-avauksen poistuminen ja avaa uudella salasanalla. Testaa tavallinen avaaminen myös toisella laitteella. Avaintiedostoholveissa pika-avausta ei tarjota.
7. Poista testiholvi luettelosta ja palauta se paikallisten holvien kautta. Kokeile pysyvää poistoa vain hävitettävällä kopiolla. Tarkista ensin väärä vahvistusnimi. Käytä oikeaa nimeä vasta, kun olet varmistanut kohteen. Ulkoiset versiot säilyvät.

## Lukija, editori ja holvin sijainti 0.3.1

1. Kokeile kumpaakin holvimuotoa Androidissa ja työpöydällä ilman verkkoyhteyttä. Tuo itse luotu kaksisivuinen PDF ja UTF-8-muotoiset TXT-, MD-, LOG- ja CSV-tiedostot. Poista pienoiskuvat käytöstä.
2. Napauta PDF:ää Androidissa tai valitse työpöydällä Lue PDF. Vaihda sivua, suurenna ja lukitse. Tarkista, että sisältö poistuu näkyvistä. Kokeile myös viallista testitiedostoa ja yli 16 MiB:n tiedostoa.
3. Avaa teksti, kirjoita ääkkösiä ja emoji. Paina Tallenna tai työpöydällä Ctrl+S. Lukitse, avaa uudelleen ja vertaa vietyä tiedostoa odotettuun tulokseen. Jos rivinvaihdot vaihtelevat, muokkaus voi yhtenäistää ne ensimmäisen mukaan. Tarkista myös tyhjä teksti, virheellinen UTF-8, yli 1 MiB:n tiedosto ja vain luku -tila.
4. Muokkaa uudelleen ja peru sulkeminen. Tarkista, että luonnos säilyy. Lukitse tallentamatta ja varmista, että viimeksi tallennettu sisältö säilyi ja luonnos hävisi.
5. Valitse Nimeä holvi uudelleen. Tarkista nimiristiriita ja avaus uudella nimellä. Valitse Vaihda holvin sijaintia. Tarkista uuden ja alkuperäisen kopion eheys erikseen. Androidissa vaihdetaan ulkoisten kopioiden kohdekansiota ja työskentely jatkuu paikallisesti.
6. Androidissa muuta erikseen viimeisimmän ulkoisen testikopion tavuja. Tallenna uusi paikallinen muutos. Tarkista ristiriitailmoitus, paikallinen sisältö ja ulkoisen kopion säilyminen. Valitse uusi kohdekansio ja testaa palautus.

## Windows–Android–Linux-siirtomatriisi

Windowsissa avaa Visual Studion x64 Developer PowerShell projektin juuressa. Tarvitset C++-työkalut, Windows SDK:n, WebView2:n, vakaan MSVC-Rustin, Node.js:n, npm:n ja Python 3:n. Suorita `./scripts/build-windows.ps1`. Tarkista tiedostot hakemistossa `artifacts/0.3.1-alpha`. Tarkistussumman saat komennolla `Get-FileHash .\SoroCrypt.exe -Algorithm SHA256`.

Tee kaikki kahdeksan yhdistelmää molempiin suuntiin. Tee vertailu myös Linuxilla. Kirjaa lähde, kohde, sovelluksen versio, muoto, avaustapa ja tulos jokaiselle kokeelle.

| Avaustapa | Yksi tiedosto | Lohkokansio |
|---|---|---|
| Salasana | ☐ | ☐ |
| Pelkkä avaintiedosto | ☐ | ☐ |
| Salasana JA avaintiedosto | ☐ | ☐ |
| Salasana TAI avaintiedosto | ☐ | ☐ |

1. Luo ensin Windowsissa ja toisella kierroksella Androidissa. Käytä Unicode-testisalasanaa ja generoi tarvittaessa uusi .sorokey erilliseen paikkaan. Käytä aina synteettistä aineistoa. Tuo myös tyhjät kansiot ja usean lohkon tiedosto.
2. Siirrä salattu tiedosto tai koko lohkokansio ja erillistä reittiä avain. Nimeä avain uudelleen. Androidissa valitse lohkokansion juuri, jossa index sijaitsee. Valitse tuotu paikalliskopio.
3. Tarkista oikeat ja väärät tunnisteet. JA vaatii molemmat. TAI avataan ensin pelkällä salasanalla ja uudelleen pelkällä avaimella. Kokeile väärää avainta ilman salasanaa. Tarkista eheys.
4. Tee uusi holvi uusilla tunnisteilla kohdelaitteessa. Vaihda avain tai poista se valitsemalla salasana. Vaihda myös tallennustapaa, siirrä tulos takaisin ja avaa uusilla tunnisteilla. Alkuperäisen tulee aueta vanhoilla tunnisteilla. Tarkista myös vanhan SORO0001-holvin siirtyminen.
5. Vie aineisto tyhjään kansioon. Vertaa kaikkia suhteellisia polkuja, tyhjiä kansioita ja tavusisältöjä. Linuxissa käytä `diff -r` ja Windowsissa esimerkiksi `Get-FileHash` jokaiselle tiedostoparille. Tee sama testikierros toisin päin.
