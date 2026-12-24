// SPDX-License-Identifier: Apache-2.0
/** The builder's words. The generator brings its own, as it brings its own builder. */
const en = {
  finish: "Material", colour: "Colour", accent: "Second colour", wear: "Wearing", backdrop: "Backdrop", glow: "Glow",
  kind: { robo: "Robot", cat: "Cat", sprite: "Leaf sprite", crystal: "Crystal", wizard: "Wizard", drone: "Drone" },
  finishes: { glossy: "Glossy", soft: "Soft", toon: "Cartoon", metal: "Metal", glass: "Glass", holo: "Hologram" },
  accessory: { none: "Nothing", headphones: "Headphones", glasses: "Glasses", crown: "Crown", halo: "Halo", bow: "Bow", flower: "Flower" },
  backdrops: { night: "Night", dusk: "Dusk", ocean: "Ocean", forest: "Forest", ember: "Ember", dawn: "Dawn", paper: "Paper", slate: "Slate" },
  info: (backend: string, ms: string) => `PixiJS 3D on ${backend}, ${ms} ms to draw a frame on this device`,
  starting: "Starting the 3D renderer…", failed: "3D drawing is not available on this device.",
};
const ar: typeof en = {
  finish: "المادة", colour: "اللون", accent: "اللون الثاني", wear: "ترتدي", backdrop: "الخلفية", glow: "توهج",
  kind: { robo: "روبوت", cat: "قطة", sprite: "عفريت الأوراق", crystal: "بلورة", wizard: "ساحر", drone: "مسيّرة" },
  finishes: { glossy: "لامعة", soft: "ناعمة", toon: "كرتونية", metal: "معدن", glass: "زجاج", holo: "هولوغرام" },
  accessory: { none: "لا شيء", headphones: "سماعات", glasses: "نظارة", crown: "تاج", halo: "هالة", bow: "ربطة", flower: "زهرة" },
  backdrops: { night: "ليل", dusk: "غسق", ocean: "محيط", forest: "غابة", ember: "جمر", dawn: "فجر", paper: "ورق", slate: "أردواز" },
  info: (backend, ms) => `‏PixiJS 3D عبر ${backend}، ${ms} م.ث لرسم الإطار على هذا الجهاز`,
  starting: "يجري تشغيل الرسم ثلاثي الأبعاد…", failed: "الرسم ثلاثي الأبعاد غير متاح على هذا الجهاز.",
};
export const words = (lang: string) => (lang.startsWith("ar") ? ar : en);
