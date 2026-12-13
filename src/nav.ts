// The ATLAS navigation, from the Owner's mockup.
// Every section is listed; ones that aren't built yet are greyed out and open a "Not built yet" page.
// When a section gets built: give it a real `screen` and remove `soon`.

export type Screen = "home" | "chat" | "inbox" | "mission" | "projects" | "offices" | "scene" | "models"
  | "storage" | "safety" | "activity" | "settings" | "lessons" | "soon";

export interface NavItem {
  id: string; label: string; icon: string;
  screen: Screen;          // which screen opens
  channel?: string;        // for chat entries: which conversation opens
  soon?: { what: string; step: string };  // not built yet: what it will be + where it is in the plan
}

const soon = (id: string, label: string, icon: string, what: string, step: string): NavItem =>
  ({ id, label, icon, screen: "soon", soon: { what, step } });

export const NAV: [string, NavItem[]][] = [
  ["Organisation", [
    { id: "home", label: "Orbital", icon: "orbit", screen: "home" },
    { id: "council", label: "Executive Council", icon: "council", screen: "chat", channel: "council" },
    { id: "offices", label: "Offices", icon: "hex", screen: "offices" },
    { id: "safety", label: "Owner Control", icon: "crown", screen: "safety" },
    { id: "activity", label: "Activity", icon: "clock", screen: "activity" },
  ]],
  ["Operations", [
    { id: "mission", label: "Mission Control", icon: "pulse", screen: "mission" },
    { id: "projects", label: "Projects & Tasks", icon: "folder", screen: "projects" },
    { id: "chat", label: "Communications", icon: "chat", screen: "chat", channel: "atlas" },
    { id: "inbox", label: "Owner Inbox", icon: "inbox", screen: "inbox" },
  ]],
  ["Technical", [
    { id: "models", label: "Model Intelligence", icon: "cpu", screen: "models" },
    { id: "storage", label: "Storage & Continuity", icon: "drive", screen: "storage" },
    soon("security", "Security Centre", "shield", "Camera and microphone switches, the Password Vault, the Clipboard Firewall and security alerts, all in one place.", "Next up: step 1 of the build order."),
    soon("browser", "Browser", "globe", "A built-in browser ATLAS can use with your approval, with a clear banner whenever ATLAS is in control.", "Step 5 of the build order."),
    soon("integrations", "Google Integration", "link", "Gmail, Drive and Docs. Reading first; anything sent or changed needs your approval.", "Step 5 of the build order."),
    soon("lab", "Build & Sandbox Lab", "code", "A safe, isolated place where offices can build and run code without touching the rest of the PC.", "Step 2 of the build order."),
  ]],
  ["Knowledge & Life", [
    { id: "lessons", label: "Lessons", icon: "book", screen: "lessons" },
    soon("research", "Research & Knowledge", "book", "Research with sources, confidence and verification, plus a browsable view of everything ATLAS knows.", "Step 4 of the build order (needs your yes to go online)."),
    soon("life", "Life Intelligence", "heart", "Routines, plans and the Life Simulator. Private, opt-in and locked by default.", "Step 8 of the build order."),
  ]],
  ["Creative", [
    { id: "visual", label: "Visual Design", icon: "brush", screen: "chat", channel: "visual" },
    { id: "scene", label: "Scene Builder", icon: "box", screen: "scene" },
    soon("media", "Media Studio", "film", "One studio for pictures, clips, voice and music with a timeline. Pictures, edits and clips already work in Visual Design.", "Step 6 of the build order."),
    soon("game", "Game Companion", "game", "Single-player help: strategy notes, save protection and mod safety checks.", "Step 9 of the build order."),
  ]],
  ["Systems", [
    soon("features", "Feature Catalogue", "grid", "Every feature from the master spec with its real status: planned, in development or released.", "Step 7 of the build order."),
    soon("culture", "Organisational Culture", "users", "Rest Cycles, Roast Sessions, the Jail, Credit Where It's Due and the rest of office culture.", "Step 7 of the build order."),
    soon("ownersys", "Owner Systems", "star", "Owner's Imprint, Overrule Archive, Emergency Voice, The Debt and Ownership Review.", "Step 7 of the build order."),
    soon("pets", "Orbital Menagerie", "paw", "One decorative pet per office.", "Step 7 of the build order."),
    soon("blackmarket", "The Black Market", "mask", "A locked, satirical side room of experiments, bets and jokes.", "Step 7 of the build order."),
  ]],
  ["Product", [
    soon("review", "Spec Review", "flag", "Open questions and conflicts in the master spec, laid out for you to decide.", "Step 9 of the build order."),
    { id: "settings", label: "Settings", icon: "gear", screen: "settings" },
  ]],
];

export const ALL: NavItem[] = NAV.flatMap(([, items]) => items);
export const groupOf = (id: string) => NAV.find(([, items]) => items.some((i) => i.id === id))?.[0] ?? "";
export const find = (id: string) => ALL.find((i) => i.id === id);
