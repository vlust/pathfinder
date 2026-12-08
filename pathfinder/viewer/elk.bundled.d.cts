/* The part of ELK's API the drawings use: a graph of nodes, ports and
 * edges goes in, and comes back with every shape placed and every edge
 * routed as sections of orthogonal points. */
declare namespace ELK {
  type LayoutOptions = Record<string, string>;
  interface ElkPoint {
    x: number;
    y: number;
  }
  interface ElkShape {
    id?: string;
    x?: number;
    y?: number;
    width?: number;
    height?: number;
    labels?: ElkLabel[];
    layoutOptions?: LayoutOptions;
  }
  interface ElkLabel extends ElkShape {
    text?: string;
  }
  interface ElkPort extends ElkShape {
    id: string;
  }
  interface ElkEdgeSection {
    id?: string;
    startPoint: ElkPoint;
    endPoint: ElkPoint;
    bendPoints?: ElkPoint[];
  }
  interface ElkExtendedEdge {
    id: string;
    sources: string[];
    targets: string[];
    sections?: ElkEdgeSection[];
    labels?: ElkLabel[];
    container?: string;
  }
  interface ElkNode extends ElkShape {
    id: string;
    children?: ElkNode[];
    ports?: ElkPort[];
    edges?: ElkExtendedEdge[];
  }
}
declare class ELK {
  constructor(options?: Record<string, unknown>);
  layout(graph: ELK.ElkNode): Promise<ELK.ElkNode>;
}
export = ELK;
