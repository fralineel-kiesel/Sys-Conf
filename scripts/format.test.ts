// Tests der Formatier-Helfer (src/format.ts): npm test
import { breakParts, isShortValue } from "../src/format.ts";

const eq = (a: unknown, b: unknown, msg: string) => {
  const A = JSON.stringify(a);
  const B = JSON.stringify(b);
  if (A !== B) { console.log("FAIL", msg, A, "!=", B); process.exitCode = 1; }
  else console.log("ok  ", msg);
};

// --- Umbruch von Werten (Designfehler „öffentliche IP“) ---
eq(isShortValue("185.148.124.50"), true, "IPv4 ist kurz");
eq(isShortValue("255.255.255.255/32"), true, "IPv4 mit Präfix ist kurz");
eq(isShortValue("A4-C3-F0-12-34-56"), true, "MAC ist kurz");
eq(isShortValue("2a02:1210:5e0c:a100:1c2d:3e4f:5a6b:7c8d"), false, "IPv6 ist lang");
eq(isShortValue("keine Angabe"), false, "Text mit Leerzeichen ist nicht kurz");
eq(breakParts("192.168.1.1"), ["192.168.1.1"], "kurze Werte bleiben ganz");
eq(breakParts("2a02:1210:5e0c:a100:1c2d:3e4f:5a6b:7c8d").length, 8, "IPv6: Umbruch nach jedem Doppelpunkt");
eq(breakParts("2a02:1210:5e0c:a100:1c2d:3e4f:5a6b:7c8d")[0], "2a02:", "Doppelpunkt bleibt vorne");
eq(breakParts("C:\\Users\\muster\\Documents\\Berichte").join(""), "C:\\Users\\muster\\Documents\\Berichte", "Teile ergeben wieder den Wert");
eq(breakParts("ein Text mit Leerzeichen"), ["ein Text mit Leerzeichen"], "Text bricht normal an Leerzeichen");
