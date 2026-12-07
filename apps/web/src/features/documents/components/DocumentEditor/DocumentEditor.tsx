interface DocumentEditorProps {
  bindEditorElement: (element: HTMLElement | null) => void;
}

export const DocumentEditor = ({ bindEditorElement }: DocumentEditorProps) => (
  <section className="paper-card paper-dogear grid content-start gap-sm p-md" aria-label="Document body">
    <div ref={bindEditorElement} className="mx-auto w-full max-w-[46rem]" />
  </section>
);
