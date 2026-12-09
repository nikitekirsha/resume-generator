//! The regions phone numbers can be read in: ISO 3166 code, English name and calling code.

use std::cmp::Ordering;

/// A region a phone number without a country code can be read in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhoneRegion {
    /// ISO 3166 alpha-2 code, for example `DE`.
    pub code: &'static str,
    /// English name, for example `Germany`.
    pub name: &'static str,
    /// International calling code, for example `49`.
    pub calling_code: u16,
}

/// Every region the phone number library knows, sorted by name.
pub fn phone_regions() -> Vec<PhoneRegion> {
    let mut regions: Vec<PhoneRegion> = REGION_NAMES
        .iter()
        .filter_map(|&(code, name)| {
            let id: phonenumber::country::Id = code.parse().ok()?;
            let metadata = phonenumber::metadata::DATABASE.by_id(id.as_ref())?;
            Some(PhoneRegion {
                code,
                name,
                calling_code: metadata.country_code(),
            })
        })
        .collect();
    regions.sort_by(|a, b| compare_names(a.name, b.name));
    regions
}

/// The calling code of the region `code` (case ignored), or `None` for an unknown region.
pub fn calling_code(code: &str) -> Option<u16> {
    phone_regions()
        .into_iter()
        .find(|region| region.code.eq_ignore_ascii_case(code))
        .map(|region| region.calling_code)
}

/// The calling code typed text with `+` begins with ("+7 912" is 7, "+3804" is 380), or `None`
/// for text without `+` or whose digits do not begin with a known code yet ("+38").
pub fn leading_calling_code(text: &str) -> Option<u16> {
    let digits: String = text
        .trim()
        .strip_prefix('+')?
        .chars()
        .filter(|c| !c.is_whitespace() && !"-().".contains(*c))
        .take_while(char::is_ascii_digit)
        .take(3)
        .collect();
    (1..=digits.len()).find_map(|len| {
        let code: u16 = digits.get(..len)?.parse().ok()?;
        phonenumber::metadata::DATABASE
            .region(&code)
            .is_some()
            .then_some(code)
    })
}

/// The main region of the calling code `code` (`1` is `US`, `7` is `RU`), or `None` for a code
/// no region has.
pub fn main_region_of_calling_code(code: u16) -> Option<&'static str> {
    let main = phonenumber::metadata::DATABASE
        .region(&code)?
        .into_iter()
        .next()?
        .to_owned();
    REGION_NAMES
        .iter()
        .map(|&(region, _)| region)
        .find(|region| *region == main)
}

/// An example mobile number of the region `code` as it is written there, without the country
/// code ("8 (912) 345-67-89" in Russia), or `None` for an unknown region.
pub fn example_national_phone(code: &str) -> Option<String> {
    let id: phonenumber::country::Id = code.to_uppercase().parse().ok()?;
    let metadata = phonenumber::metadata::DATABASE.by_id(id.as_ref())?;
    let example = metadata
        .descriptors()
        .mobile()
        .or_else(|| metadata.descriptors().fixed_line())?
        .example()?;
    let number = phonenumber::parse(Some(id), example).ok()?;
    Some(
        number
            .format()
            .mode(phonenumber::Mode::National)
            .to_string(),
    )
}

fn compare_names(a: &str, b: &str) -> Ordering {
    a.to_lowercase().cmp(&b.to_lowercase())
}

const REGION_NAMES: &[(&str, &str)] = &[
    ("AD", "Andorra"),
    ("AE", "United Arab Emirates"),
    ("AF", "Afghanistan"),
    ("AG", "Antigua and Barbuda"),
    ("AI", "Anguilla"),
    ("AL", "Albania"),
    ("AM", "Armenia"),
    ("AO", "Angola"),
    ("AR", "Argentina"),
    ("AS", "American Samoa"),
    ("AT", "Austria"),
    ("AU", "Australia"),
    ("AW", "Aruba"),
    ("AX", "Åland Islands"),
    ("AZ", "Azerbaijan"),
    ("BA", "Bosnia and Herzegovina"),
    ("BB", "Barbados"),
    ("BD", "Bangladesh"),
    ("BE", "Belgium"),
    ("BF", "Burkina Faso"),
    ("BG", "Bulgaria"),
    ("BH", "Bahrain"),
    ("BI", "Burundi"),
    ("BJ", "Benin"),
    ("BL", "Saint Barthélemy"),
    ("BM", "Bermuda"),
    ("BN", "Brunei"),
    ("BO", "Bolivia"),
    ("BQ", "Caribbean Netherlands"),
    ("BR", "Brazil"),
    ("BS", "Bahamas"),
    ("BT", "Bhutan"),
    ("BW", "Botswana"),
    ("BY", "Belarus"),
    ("BZ", "Belize"),
    ("CA", "Canada"),
    ("CC", "Cocos (Keeling) Islands"),
    ("CD", "Congo (DRC)"),
    ("CF", "Central African Republic"),
    ("CG", "Congo (Republic)"),
    ("CH", "Switzerland"),
    ("CI", "Côte d'Ivoire"),
    ("CK", "Cook Islands"),
    ("CL", "Chile"),
    ("CM", "Cameroon"),
    ("CN", "China"),
    ("CO", "Colombia"),
    ("CR", "Costa Rica"),
    ("CU", "Cuba"),
    ("CV", "Cape Verde"),
    ("CW", "Curaçao"),
    ("CX", "Christmas Island"),
    ("CY", "Cyprus"),
    ("CZ", "Czechia"),
    ("DE", "Germany"),
    ("DJ", "Djibouti"),
    ("DK", "Denmark"),
    ("DM", "Dominica"),
    ("DO", "Dominican Republic"),
    ("DZ", "Algeria"),
    ("EC", "Ecuador"),
    ("EE", "Estonia"),
    ("EG", "Egypt"),
    ("EH", "Western Sahara"),
    ("ER", "Eritrea"),
    ("ES", "Spain"),
    ("ET", "Ethiopia"),
    ("FI", "Finland"),
    ("FJ", "Fiji"),
    ("FK", "Falkland Islands"),
    ("FM", "Micronesia"),
    ("FO", "Faroe Islands"),
    ("FR", "France"),
    ("GA", "Gabon"),
    ("GB", "United Kingdom"),
    ("GD", "Grenada"),
    ("GE", "Georgia"),
    ("GF", "French Guiana"),
    ("GG", "Guernsey"),
    ("GH", "Ghana"),
    ("GI", "Gibraltar"),
    ("GL", "Greenland"),
    ("GM", "Gambia"),
    ("GN", "Guinea"),
    ("GP", "Guadeloupe"),
    ("GQ", "Equatorial Guinea"),
    ("GR", "Greece"),
    ("GT", "Guatemala"),
    ("GU", "Guam"),
    ("GW", "Guinea-Bissau"),
    ("GY", "Guyana"),
    ("HK", "Hong Kong"),
    ("HN", "Honduras"),
    ("HR", "Croatia"),
    ("HT", "Haiti"),
    ("HU", "Hungary"),
    ("ID", "Indonesia"),
    ("IE", "Ireland"),
    ("IL", "Israel"),
    ("IM", "Isle of Man"),
    ("IN", "India"),
    ("IO", "British Indian Ocean Territory"),
    ("IQ", "Iraq"),
    ("IR", "Iran"),
    ("IS", "Iceland"),
    ("IT", "Italy"),
    ("JE", "Jersey"),
    ("JM", "Jamaica"),
    ("JO", "Jordan"),
    ("JP", "Japan"),
    ("KE", "Kenya"),
    ("KG", "Kyrgyzstan"),
    ("KH", "Cambodia"),
    ("KI", "Kiribati"),
    ("KM", "Comoros"),
    ("KN", "Saint Kitts and Nevis"),
    ("KP", "North Korea"),
    ("KR", "South Korea"),
    ("KW", "Kuwait"),
    ("KY", "Cayman Islands"),
    ("KZ", "Kazakhstan"),
    ("LA", "Laos"),
    ("LB", "Lebanon"),
    ("LC", "Saint Lucia"),
    ("LI", "Liechtenstein"),
    ("LK", "Sri Lanka"),
    ("LR", "Liberia"),
    ("LS", "Lesotho"),
    ("LT", "Lithuania"),
    ("LU", "Luxembourg"),
    ("LV", "Latvia"),
    ("LY", "Libya"),
    ("MA", "Morocco"),
    ("MC", "Monaco"),
    ("MD", "Moldova"),
    ("ME", "Montenegro"),
    ("MF", "Saint Martin"),
    ("MG", "Madagascar"),
    ("MH", "Marshall Islands"),
    ("MK", "North Macedonia"),
    ("ML", "Mali"),
    ("MM", "Myanmar"),
    ("MN", "Mongolia"),
    ("MO", "Macao"),
    ("MP", "Northern Mariana Islands"),
    ("MQ", "Martinique"),
    ("MR", "Mauritania"),
    ("MS", "Montserrat"),
    ("MT", "Malta"),
    ("MU", "Mauritius"),
    ("MV", "Maldives"),
    ("MW", "Malawi"),
    ("MX", "Mexico"),
    ("MY", "Malaysia"),
    ("MZ", "Mozambique"),
    ("NA", "Namibia"),
    ("NC", "New Caledonia"),
    ("NE", "Niger"),
    ("NF", "Norfolk Island"),
    ("NG", "Nigeria"),
    ("NI", "Nicaragua"),
    ("NL", "Netherlands"),
    ("NO", "Norway"),
    ("NP", "Nepal"),
    ("NR", "Nauru"),
    ("NU", "Niue"),
    ("NZ", "New Zealand"),
    ("OM", "Oman"),
    ("PA", "Panama"),
    ("PE", "Peru"),
    ("PF", "French Polynesia"),
    ("PG", "Papua New Guinea"),
    ("PH", "Philippines"),
    ("PK", "Pakistan"),
    ("PL", "Poland"),
    ("PM", "Saint Pierre and Miquelon"),
    ("PR", "Puerto Rico"),
    ("PS", "Palestine"),
    ("PT", "Portugal"),
    ("PW", "Palau"),
    ("PY", "Paraguay"),
    ("QA", "Qatar"),
    ("RE", "Réunion"),
    ("RO", "Romania"),
    ("RS", "Serbia"),
    ("RU", "Russia"),
    ("RW", "Rwanda"),
    ("SA", "Saudi Arabia"),
    ("SB", "Solomon Islands"),
    ("SC", "Seychelles"),
    ("SD", "Sudan"),
    ("SE", "Sweden"),
    ("SG", "Singapore"),
    ("SH", "Saint Helena"),
    ("SI", "Slovenia"),
    ("SJ", "Svalbard and Jan Mayen"),
    ("SK", "Slovakia"),
    ("SL", "Sierra Leone"),
    ("SM", "San Marino"),
    ("SN", "Senegal"),
    ("SO", "Somalia"),
    ("SR", "Suriname"),
    ("SS", "South Sudan"),
    ("ST", "São Tomé and Príncipe"),
    ("SV", "El Salvador"),
    ("SX", "Sint Maarten"),
    ("SY", "Syria"),
    ("SZ", "Eswatini"),
    ("TC", "Turks and Caicos Islands"),
    ("TD", "Chad"),
    ("TG", "Togo"),
    ("TH", "Thailand"),
    ("TJ", "Tajikistan"),
    ("TK", "Tokelau"),
    ("TL", "Timor-Leste"),
    ("TM", "Turkmenistan"),
    ("TN", "Tunisia"),
    ("TO", "Tonga"),
    ("TR", "Türkiye"),
    ("TT", "Trinidad and Tobago"),
    ("TV", "Tuvalu"),
    ("TW", "Taiwan"),
    ("TZ", "Tanzania"),
    ("UA", "Ukraine"),
    ("UG", "Uganda"),
    ("US", "United States"),
    ("UY", "Uruguay"),
    ("UZ", "Uzbekistan"),
    ("VA", "Vatican City"),
    ("VC", "Saint Vincent and the Grenadines"),
    ("VE", "Venezuela"),
    ("VG", "British Virgin Islands"),
    ("VI", "U.S. Virgin Islands"),
    ("VN", "Vietnam"),
    ("VU", "Vanuatu"),
    ("WF", "Wallis and Futuna"),
    ("WS", "Samoa"),
    ("XK", "Kosovo"),
    ("YE", "Yemen"),
    ("YT", "Mayotte"),
    ("ZA", "South Africa"),
    ("ZM", "Zambia"),
    ("ZW", "Zimbabwe"),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn find(code: &str) -> PhoneRegion {
        phone_regions()
            .into_iter()
            .find(|region| region.code == code)
            .expect("the region is listed")
    }

    #[test]
    fn regions_carry_their_calling_codes() {
        assert_eq!(find("DE").calling_code, 49);
        assert_eq!(find("US").calling_code, 1);
        assert_eq!(find("GB").calling_code, 44);
    }

    #[test]
    fn regions_are_sorted_by_name() {
        let names: Vec<String> = phone_regions()
            .iter()
            .map(|region| region.name.to_lowercase())
            .collect();
        let mut sorted = names.clone();
        sorted.sort();
        assert_eq!(names, sorted);
    }

    #[test]
    fn every_region_the_system_may_report_is_listed() {
        let regions = phone_regions();
        for code in ["DE", "US", "CA", "MX", "PH", "RU", "JP", "BR", "IN", "FR"] {
            assert!(regions.iter().any(|region| region.code == code), "{code}");
        }
        assert!(regions.len() > 200);
    }

    #[test]
    fn the_calling_code_of_an_unknown_region_is_none() {
        assert_eq!(calling_code("de"), Some(49));
        assert_eq!(calling_code("ZZ"), None);
    }

    #[test]
    fn typed_digits_after_plus_name_their_calling_code_once_it_is_complete() {
        assert_eq!(leading_calling_code("+7 912"), Some(7));
        assert_eq!(leading_calling_code("+380 44"), Some(380));
        assert_eq!(leading_calling_code("+38"), None);
        assert_eq!(leading_calling_code("8 912"), None);
    }

    #[test]
    fn a_calling_code_belongs_to_its_main_region() {
        assert_eq!(main_region_of_calling_code(7), Some("RU"));
        assert_eq!(main_region_of_calling_code(1), Some("US"));
        assert_eq!(main_region_of_calling_code(995), Some("GE"));
        assert_eq!(main_region_of_calling_code(999), None);
    }

    #[test]
    fn an_example_number_is_written_as_in_its_region() {
        let russian = example_national_phone("ru").expect("an example");
        assert!(russian.starts_with('8'), "{russian}");
        assert_eq!(example_national_phone("ZZ"), None);
    }
}
