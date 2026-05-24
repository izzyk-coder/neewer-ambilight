// Top-level React error boundary.
//
// Without this, a render-time exception in any descendant (e.g. accessing
// `.bounds.x` on an undefined display) makes React unmount the entire app
// silently — the user sees an empty window with no clue what happened.
// Here we catch the error, log it to the console for devtools, and render a
// minimal card so the failure is visible and the message + stack are
// recoverable.

import { Component, type ErrorInfo, type ReactNode } from 'react';

interface Props {
  children: ReactNode;
}

interface State {
  error: Error | null;
  componentStack: string | null;
}

export class ErrorBoundary extends Component<Props, State> {
  state: State = { error: null, componentStack: null };

  static getDerivedStateFromError(error: Error): Partial<State> {
    return { error };
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    // Keep this in the console so the user can copy the full stack from
    // devtools even after the on-screen card is dismissed.
    // eslint-disable-next-line no-console
    console.error('[ErrorBoundary] render crash:', error, info);
    this.setState({ componentStack: info.componentStack ?? null });
  }

  handleReset = () => {
    this.setState({ error: null, componentStack: null });
  };

  render() {
    const { error, componentStack } = this.state;
    if (!error) return this.props.children;

    return (
      <div className="flex min-h-screen w-full items-center justify-center bg-background p-6 text-foreground">
        <div className="w-full max-w-2xl rounded-lg border border-destructive/40 bg-card/80 p-6 shadow-lg">
          <h1 className="mb-2 text-lg font-semibold text-destructive">
            Something went wrong
          </h1>
          <p className="mb-4 text-sm text-muted-foreground">
            The UI hit an unhandled error. The app itself is still running — you
            can try to recover, or reload the window.
          </p>
          <pre className="mb-3 max-h-40 overflow-auto rounded-md bg-muted/40 p-3 font-mono text-xs text-foreground">
            {error.message || String(error)}
          </pre>
          {error.stack && (
            <details className="mb-3">
              <summary className="cursor-pointer text-xs text-muted-foreground">
                Error stack
              </summary>
              <pre className="mt-2 max-h-64 overflow-auto rounded-md bg-muted/30 p-3 font-mono text-[11px] text-muted-foreground">
                {error.stack}
              </pre>
            </details>
          )}
          {componentStack && (
            <details className="mb-3">
              <summary className="cursor-pointer text-xs text-muted-foreground">
                Component stack
              </summary>
              <pre className="mt-2 max-h-64 overflow-auto rounded-md bg-muted/30 p-3 font-mono text-[11px] text-muted-foreground">
                {componentStack}
              </pre>
            </details>
          )}
          <div className="flex gap-2">
            <button
              type="button"
              onClick={this.handleReset}
              className="rounded-md border border-border bg-background px-3 py-1.5 text-xs hover:bg-accent/50"
            >
              Try again
            </button>
            <button
              type="button"
              onClick={() => window.location.reload()}
              className="rounded-md border border-border bg-background px-3 py-1.5 text-xs hover:bg-accent/50"
            >
              Reload window
            </button>
          </div>
        </div>
      </div>
    );
  }
}
