export interface IndianRegionOption {
  code: string;
  label: string;
  category: "central" | "state" | "ut";
}

export const INDIAN_CALENDAR_REGIONS: IndianRegionOption[] = [
  { code: "CENTRAL", label: "Central Govt (DoPT)", category: "central" },
  { code: "AP", label: "Andhra Pradesh (AP)", category: "state" },
  { code: "AR", label: "Arunachal Pradesh (AR)", category: "state" },
  { code: "AS", label: "Assam (AS)", category: "state" },
  { code: "BR", label: "Bihar (BR)", category: "state" },
  { code: "CG", label: "Chhattisgarh (CG)", category: "state" },
  { code: "GA", label: "Goa (GA)", category: "state" },
  { code: "GJ", label: "Gujarat (GJ)", category: "state" },
  { code: "HR", label: "Haryana (HR)", category: "state" },
  { code: "HP", label: "Himachal Pradesh (HP)", category: "state" },
  { code: "JH", label: "Jharkhand (JH)", category: "state" },
  { code: "KA", label: "Karnataka (KA)", category: "state" },
  { code: "KL", label: "Kerala (KL)", category: "state" },
  { code: "MP", label: "Madhya Pradesh (MP)", category: "state" },
  { code: "MH", label: "Maharashtra (MH)", category: "state" },
  { code: "MN", label: "Manipur (MN)", category: "state" },
  { code: "ML", label: "Meghalaya (ML)", category: "state" },
  { code: "MZ", label: "Mizoram (MZ)", category: "state" },
  { code: "NL", label: "Nagaland (NL)", category: "state" },
  { code: "OR", label: "Odisha (OR)", category: "state" },
  { code: "PB", label: "Punjab (PB)", category: "state" },
  { code: "RJ", label: "Rajasthan (RJ)", category: "state" },
  { code: "SK", label: "Sikkim (SK)", category: "state" },
  { code: "TN", label: "Tamil Nadu (TN)", category: "state" },
  { code: "TS", label: "Telangana (TS)", category: "state" },
  { code: "TR", label: "Tripura (TR)", category: "state" },
  { code: "UP", label: "Uttar Pradesh (UP)", category: "state" },
  { code: "UK", label: "Uttarakhand (UK)", category: "state" },
  { code: "WB", label: "West Bengal (WB)", category: "state" },
  { code: "AN", label: "Andaman & Nicobar (AN)", category: "ut" },
  { code: "CH", label: "Chandigarh (CH)", category: "ut" },
  { code: "DN", label: "Dadra & Nagar Haveli / Daman & Diu (DN)", category: "ut" },
  { code: "DL", label: "Delhi NCT (DL)", category: "ut" },
  { code: "JK", label: "Jammu & Kashmir (JK)", category: "ut" },
  { code: "LA", label: "Ladakh (LA)", category: "ut" },
  { code: "LD", label: "Lakshadweep (LD)", category: "ut" },
  { code: "PY", label: "Puducherry (PY)", category: "ut" },
];

export const ACADEMIC_SESSIONS = [
  { label: "2025-2026", start: "2025-06-01", end: "2026-04-30" },
  { label: "2026-2027", start: "2026-06-01", end: "2027-04-30" },
  { label: "2027-2028", start: "2027-06-01", end: "2028-04-30" },
  { label: "2028-2029", start: "2028-06-01", end: "2029-04-30" },
];

export function isOffSaturdayLocal(year: number, monthZeroBased: number, day: number, policy: string): boolean {
  const dow = new Date(year, monthZeroBased, day).getDay();
  if (dow !== 6) return false;
  if (policy === "all_off") return true;
  if (policy === "second_fourth_off") {
    return (day >= 8 && day <= 14) || (day >= 22 && day <= 28);
  }
  return false;
}

export function eventCoversDate(ev: { date: string; end_date?: string | null }, isoDate: string): boolean {
  if (ev.date === isoDate) return true;
  if (ev.end_date && ev.end_date >= ev.date) {
    return isoDate >= ev.date && isoDate <= ev.end_date;
  }
  return false;
}
