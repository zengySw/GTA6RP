import hero from "../assets/hero.jpg";
import cars from "../assets/cars.jpg";
import heist from "../assets/heist.jpg";
import marina from "../assets/marina.jpg";
import neon from "../assets/neon.jpg";
import keys from "../assets/keys.jpg";
import swamp from "../assets/swamp.jpg";
import avatar from "../assets/avatar.jpg";

/* All imagery is synthetic demo key art. Placeholder set: 8 files, see DESIGN.md
   «Key art to commission» for the final list and sizes.

   A Shot is one intentional crop of a photo: a focus point (CSS object-position) and a
   zoom around it. Slint port: compute source-clip-{x,y,width,height} from the focus,
   the zoom and the target aspect (helper documented in DESIGN.md). */
export interface Shot {
  src: string;
  focus: string;
  zoom?: number;
  /** Server mood: colour of the sky veil laid over the photo. */
  mood?: string;
}

export const IMG = { hero, cars, heist, marina, neon, keys, swamp, avatar };

/** Season key art: used only on Home and as the Downloads letterbox band. */
export const SEASON_ART: Shot = { src: hero, focus: "72% 58%" };
export const SEASON_BAND: Shot = { src: hero, focus: "62% 50%", zoom: 1.05 };
/** Sign-in and registration: the bridge into the city. */
export const AUTH_ART: Shot = { src: keys, focus: "50% 38%", zoom: 1.12, mood: "#FF7A59" };

export const MOODS = {
  sunset: "#FF5C8A",
  midnight: "#6D7CFF",
  harbor: "#FFB547",
  coral: "#2FD3C9",
  mangrove: "#8FD45E",
  ember: "#FF4D3D",
} as const;
