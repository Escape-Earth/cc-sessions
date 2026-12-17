import { createContext, useContext, useMemo, type ReactNode } from "react";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import { highlight } from "@/lib/format";
import { rehypeSearchHighlight } from "@/lib/highlightHast";

const PreviewSearchContext = createContext("");

export function PreviewSearchProvider({
  query,
  children,
}: {
  query: string;
  children: ReactNode;
}) {
  return <PreviewSearchContext.Provider value={query}>{children}</PreviewSearchContext.Provider>;
}

export function HighlightedText({ text }: { text: string }) {
  const query = useContext(PreviewSearchContext);
  if (!query) return text;
  return highlight(text, query).map((part, index) =>
    part.hit ? <mark key={index}>{part.t}</mark> : <span key={index}>{part.t}</span>,
  );
}

export function HighlightedMarkdown({ children }: { children: string }) {
  const query = useContext(PreviewSearchContext);
  const rehypePlugins = useMemo(
    () => (query ? [rehypeSearchHighlight(query)] : []),
    [query],
  );
  return (
    <ReactMarkdown remarkPlugins={[remarkGfm]} rehypePlugins={rehypePlugins}>
      {children}
    </ReactMarkdown>
  );
}
