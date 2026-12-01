import { Component, createRef, type ReactNode } from "react";

interface RootErrorBoundaryProps {
  children: ReactNode;
}

interface RootErrorBoundaryState {
  hasError: boolean;
}

export class RootErrorBoundary extends Component<RootErrorBoundaryProps, RootErrorBoundaryState> {
  private readonly fallbackRef = createRef<HTMLElement>();

  state: RootErrorBoundaryState = {
    hasError: false
  };

  static getDerivedStateFromError(): RootErrorBoundaryState {
    return {
      hasError: true
    };
  }

  componentDidUpdate(_previousProps: RootErrorBoundaryProps, previousState: RootErrorBoundaryState): void {
    if (this.state.hasError && !previousState.hasError) {
      this.fallbackRef.current?.focus();
    }
  }

  render() {
    if (this.state.hasError) {
      return (
        <div className="min-h-screen bg-bg text-text font-sans">
          <main
            id="main-content"
            className="mx-auto flex min-h-screen w-full max-w-4xl items-start justify-center p-lg"
          >
            <section
              aria-labelledby="root-error-heading"
              className="grid max-w-3xl gap-md rounded-panel border border-border-muted bg-surface-container p-xl"
              ref={this.fallbackRef}
              role="alert"
              tabIndex={-1}
            >
              <div className="grid gap-sm">
                <h1
                  id="root-error-heading"
                  className="m-0 font-serif text-heading-1 tracking-heading"
                >
                  Something went wrong on this screen
                </h1>
                <p className="m-0 text-text-secondary">
                  Reload this screen to get back to where you were.
                </p>
              </div>
              <button
                type="button"
                className="button-primary w-fit"
                onClick={() => window.location.reload()}
              >
                Reload
              </button>
            </section>
          </main>
        </div>
      );
    }

    return this.props.children;
  }
}
