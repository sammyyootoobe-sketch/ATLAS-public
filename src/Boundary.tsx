import { Component, type ReactNode } from "react";

/** If one screen crashes, show what went wrong and keep the rest of ATLAS working. */
export class Boundary extends Component<{ children: ReactNode; name: string }, { error: Error | null }> {
  state = { error: null as Error | null };
  static getDerivedStateFromError(error: Error) { return { error }; }
  componentDidCatch(error: Error) { console.error(`ATLAS screen "${this.props.name}" crashed:`, error); }
  render() {
    if (!this.state.error) return this.props.children;
    return <div className="empty"><b>The {this.props.name} screen hit an error</b>
      <span className="mono">{this.state.error.message}</span><br /><br />
      <button className="btn" onClick={() => this.setState({ error: null })}>Try again</button></div>;
  }
}
