export type AppPage =
  | "home"
  | "writing"
  | "knowledge"
  | "statistics"
  | "settings";

export type NavItem = {
  id: AppPage;
  label: string;
  description: string;
};
