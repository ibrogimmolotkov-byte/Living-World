/** Static, offline-capable single-player edition. The hosting site's privacy
 * setting controls access; no fake login, credentials or external API. */
export const BROWSER_EDITION=import.meta.env.VITE_BROWSER_EDITION==="true";
export const assetUrl=(relative:string)=>import.meta.env.BASE_URL+relative.replace(/^\/+/, "");
