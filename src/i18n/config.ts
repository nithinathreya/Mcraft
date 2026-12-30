import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import { isRtlLanguage, SUPPORTED_LANGUAGES } from "./languages";

const en = {
  appName: "MCraft",
  tagline: "Local-First Indian Teacher LMS",
  searchPlaceholder: "Search or run action… (⌘K)",
  sections: {
    workspace: "WORKSPACE",
    curriculum: "CURRICULUM",
    assessment: "ASSESSMENT",
  },
  nav: {
    dashboard: "Dashboard",
    courses: "Classes & LMS",
    attendance: "Attendance",
    timetable: "Timetable",
    studyPlan: "Study Plans",
    mindmap: "Mind Maps",
    ncert: "NCERT (1–12)",
    news: "Board News",
    tests: "Test Maker",
    ocrGrading: "OCR Grading",
    settings: "Settings",
  },
  actions: {
    snapAttendance: "Snap Attendance",
    openStudyPlan: "Open Study Plan",
    autoGenerate: "Auto-Generate",
    exportIcs: "Export .ics",
    lockVault: "Lock Vault",
    save: "Save",
    refresh: "Refresh Feeds",
  },
  sunbird: {
    taxonomy: "Dual Taxonomy",
    dialQr: "DIAL QR",
    printQrSheet: "Print QR Sheet",
    collections: "Collections",
    batches: "Batches",
    passbook: "Learner Passbook",
    qumlImport: "Import QuML JSON",
    qumlExport: "Export QuML JSON",
    schoolPrograms: "School Programs",
    contentReview: "Content Review",
    studyBot: "Study Bot",
    localTelemetry: "Local Telemetry",
    signingKey: "School Signing Key",
  },
};

const hi = {
  ...en,
  tagline: "स्थानीय-प्रथम भारतीय शिक्षक एलएमएस",
  searchPlaceholder: "खोजें या कार्य चलाएँ… (⌘K)",
  nav: {
    dashboard: "डैशबोर्ड",
    courses: "कक्षाएँ और एलएमएस",
    attendance: "उपस्थिति",
    timetable: "समय-सारणी",
    studyPlan: "अध्ययन योजना",
    mindmap: "माइंड मैप",
    ncert: "एनसीईआरटी (1–12)",
    news: "बोर्ड समाचार",
    tests: "परीक्षा निर्माता",
    ocrGrading: "ओसीआर मूल्यांकन",
    settings: "सेटिंग्स",
  },
  actions: {
    ...en.actions,
    snapAttendance: "उपस्थिति फोटो लें",
    openStudyPlan: "अध्ययन योजना खोलें",
    save: "सहेजें",
  },
};

const kn = {
  ...en,
  tagline: "ಸ್ಥಳೀಯ-ಮೊದಲ ಭಾರತೀಯ ಶಿಕ್ಷಕರ ಎಲ್‌ಎಂಎಸ್",
  searchPlaceholder: "ಹುಡುಕಿ ಅಥವಾ ಕ್ರಿಯೆ ನಡೆಸಿ… (⌘K)",
  nav: {
    dashboard: "ಡ್ಯಾಶ್‌ಬೋರ್ಡ್",
    courses: "ತರಗತಿಗಳು ಮತ್ತು LMS",
    attendance: "ಹಾಜರಾತಿ",
    timetable: "ವೇಳಾಪಟ್ಟಿ",
    studyPlan: "ಅಧ್ಯಯನ ಯೋಜನೆ",
    mindmap: "ಮೈಂಡ್ ಮ್ಯಾಪ್",
    ncert: "ಎನ್‌ಸಿಇಆರ್‌ಟಿ (1–12)",
    news: "ಮಂಡಳಿ ಸುದ್ದಿ",
    tests: "ಪರೀಕ್ಷಾ ತಯಾರಕ",
    ocrGrading: "OCR ಮೌಲ್ಯಮಾಪನ",
    settings: "ಸೆಟ್ಟಿಂಗ್‌ಗಳು",
  },
};

const ta = {
  ...en,
  nav: {
    ...en.nav,
    dashboard: "முகப்பு",
    courses: "வகுப்புகள் & LMS",
    attendance: "வருகைப் பதிவு",
    timetable: "கால அட்டவணை",
    studyPlan: "பாடத் திட்டம்",
    ncert: "NCERT (1–12)",
    settings: "அமைப்புகள்",
  },
};

const te = {
  ...en,
  nav: {
    ...en.nav,
    dashboard: "డ్యాష్‌బోರ್డ్",
    courses: "తరగతులు & LMS",
    attendance: "హాజరు",
    timetable: "టైమ్‌టేబుల్",
    studyPlan: "అధ్యయన ప్రణాళిక",
    ncert: "NCERT (1–12)",
    settings: "సెట్టింగ్‌లు",
  },
};

const ur = {
  ...en,
  tagline: "مقامی-اول ہندوستانی اساتذہ ایل ایم ایس",
  searchPlaceholder: "تلاش کریں یا عمل چلائیں… (⌘K)",
  sections: {
    workspace: "ورک اسپیس",
    curriculum: "نصاب",
    assessment: "تشخیص",
  },
  nav: {
    dashboard: "ڈیش بورڈ",
    courses: "کلاسز اور ایل ایم ایس",
    attendance: "حاضری",
    timetable: "ٹائم ٹیبل",
    studyPlan: "اسٹڈی پلان",
    mindmap: "مائنڈ میپ",
    ncert: "این سی ای آر ٹی (1–12)",
    news: "بورڈ کی خبریں",
    tests: "ٹیسٹ میکر",
    ocrGrading: "او سی آر گریڈنگ",
    settings: "ترتیبات",
  },
  actions: {
    ...en.actions,
    snapAttendance: "حاضری کی تصویر لیں",
    openStudyPlan: "اسٹڈی پلان کھولیں",
    save: "محفوظ کریں",
  },
};

const resources: Record<string, { translation: typeof en }> = {
  en: { translation: en },
  hi: { translation: hi },
  kn: { translation: kn },
  ta: { translation: ta },
  te: { translation: te },
  ur: { translation: ur },
};

// Register structured fallback bundles for all remaining Scheduled Indian Languages
for (const lang of SUPPORTED_LANGUAGES) {
  if (!resources[lang.code]) {
    resources[lang.code] = {
      translation: {
        ...en,
        tagline: `${lang.nativeName} — MCraft`,
      },
    };
  }
}

export function applyLanguageDirection(code: string) {
  const rtl = isRtlLanguage(code);
  document.documentElement.dir = rtl ? "rtl" : "ltr";
  document.documentElement.lang = code;
}

i18n.use(initReactI18next).init({
  resources,
  lng: "en",
  fallbackLng: "en",
  interpolation: {
    escapeValue: false,
  },
});

applyLanguageDirection("en");

export default i18n;
