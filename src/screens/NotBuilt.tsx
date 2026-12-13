import type { NavItem } from "../nav";
import { Icon } from "../Icons";

/** A section from the master spec that isn't built yet. Says so plainly; shows no pretend data. */
export function NotBuilt({ item }: { item: NavItem }) {
  return <div className="notbuilt">
    <div className="nb-icon"><Icon n={item.icon} /></div>
    <span className="nb-tag"><Icon n="lock" />Not built yet</span>
    <h1>{item.label}</h1>
    <p>{item.soon?.what}</p>
    <p className="nb-step">{item.soon?.step}</p>
  </div>;
}
