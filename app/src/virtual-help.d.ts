declare module "virtual:help" {
  interface HelpPage {
    id: string;
    title: string;
    html: string;
  }
  const pages: Record<"fr" | "en", HelpPage[]>;
  export default pages;
}
