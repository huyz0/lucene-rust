import org.apache.lucene.document.Document;
import org.apache.lucene.document.Field;
import org.apache.lucene.document.LatLonDocValuesField;
import org.apache.lucene.document.LatLonPoint;
import org.apache.lucene.document.LatLonShape;
import org.apache.lucene.document.ShapeAccess;
import org.apache.lucene.document.ShapeField.QueryRelation;
import org.apache.lucene.document.XYDocValuesField;
import org.apache.lucene.document.XYPointField;
import org.apache.lucene.document.XYShape;
import org.apache.lucene.geo.LatLonGeometry;
import org.apache.lucene.geo.XYGeometry;
import org.apache.lucene.search.IndexSearcher;
import org.apache.lucene.search.Query;
import org.apache.lucene.search.SortField;
import org.apache.lucene.spatial3d.Geo3DDocValuesField;
import org.apache.lucene.spatial3d.Geo3DPoint;
import org.apache.lucene.spatial3d.geom.GeoPoint;
import org.apache.lucene.spatial3d.geom.PlanetModel;

/**
 * {@link QueryFuzz}'s geo fields, queries and sorts. A query or sort is one token: a name and its
 * arguments joined by {@code ~}, the spaces of a {@link GeoCorpus#spec} written {@code _}. {@code
 * crates/lucene-search-integration/examples/query_fuzz/geo.rs} reads the same.
 */
final class FuzzGeo {
  private FuzzGeo() {}

  static final PlanetModel WGS84 = PlanetModel.WGS84;

  private static double d(String s) {
    return Double.parseDouble(s);
  }

  private static float f(String s) {
    return Float.parseFloat(s);
  }

  private static double[] list(String s) {
    String[] p = s.split(";");
    double[] out = new double[p.length];
    for (int k = 0; k < p.length; k++) out[k] = d(p[k]);
    return out;
  }

  static void add(Document doc, String field, String v) {
    switch (field) {
      case "ll" -> {
        String[] p = v.split(",");
        doc.add(new LatLonPoint(field, d(p[0]), d(p[1])));
        doc.add(new LatLonDocValuesField(field, d(p[0]), d(p[1])));
      }
      case "xy" -> {
        String[] p = v.split(",");
        doc.add(new XYPointField(field, f(p[0]), f(p[1])));
        doc.add(new XYDocValuesField(field, f(p[0]), f(p[1])));
      }
      case "g3" -> {
        String[] p = v.split(",");
        doc.add(new Geo3DPoint(field, WGS84, d(p[0]), d(p[1])));
        GeoPoint g = new GeoPoint(WGS84, Math.toRadians(d(p[0])), Math.toRadians(d(p[1])));
        doc.add(new Geo3DDocValuesField(field, g, WGS84));
      }
      case "shape" -> {
        LatLonGeometry g;
        Field[] triangles;
        try {
          g = GenGeoShapes.parseLatLon(v.replace('_', ' '));
          triangles = GenGeoShapes.fields(field, g);
        } catch (IllegalArgumentException e) {
          return; // a ring that crosses itself: the document goes without
        }
        for (Field x : triangles) doc.add(x);
        doc.add(GenGeoShapes.latLonDocValue(field, g));
      }
      case "xs" -> {
        XYGeometry g;
        Field[] triangles;
        try {
          g = GenGeoShapes.parseXY(v.replace('_', ' '));
          triangles = GenGeoShapes.xyFields(field, g);
        } catch (IllegalArgumentException e) {
          return;
        }
        for (Field x : triangles) doc.add(x);
        doc.add(GenGeoShapes.xyDocValue(field, g));
      }
      default -> throw new IllegalArgumentException(field);
    }
  }

  static Query query(String spec) {
    String[] a = spec.replace('_', ' ').split("~");
    QueryRelation rel = null;
    if (a.length > 1 && a[1].matches("INTERSECTS|WITHIN|DISJOINT|CONTAINS")) {
      rel = QueryRelation.valueOf(a[1]);
    }
    return switch (a[0]) {
      case "box" -> LatLonPoint.newBoxQuery("ll", d(a[1]), d(a[2]), d(a[3]), d(a[4]));
      case "dvbox" ->
          LatLonDocValuesField.newSlowBoxQuery("ll", d(a[1]), d(a[2]), d(a[3]), d(a[4]));
      case "dist" -> LatLonPoint.newDistanceQuery("ll", d(a[1]), d(a[2]), d(a[3]));
      case "dvdist" -> LatLonDocValuesField.newSlowDistanceQuery("ll", d(a[1]), d(a[2]), d(a[3]));
      case "poly" -> LatLonPoint.newPolygonQuery("ll", VerifyGeoPoints.polygons(a[1]));
      case "dvpoly" -> LatLonDocValuesField.newSlowPolygonQuery("ll", VerifyGeoPoints.polygons(a[1]));
      case "geom" -> LatLonPoint.newGeometryQuery("ll", rel, VerifyGeoPoints.latLon(a[2]));
      case "dvgeom" ->
          LatLonDocValuesField.newSlowGeometryQuery("ll", rel, VerifyGeoPoints.latLon(a[2]));
      case "feature" ->
          LatLonPoint.newDistanceFeatureQuery("ll", f(a[1]), d(a[2]), d(a[3]), d(a[4]));
      case "xygeom" -> XYPointField.newGeometryQuery("xy", VerifyGeoPoints.xy(a[1]));
      case "xydvgeom" -> XYDocValuesField.newSlowGeometryQuery("xy", VerifyGeoPoints.xy(a[1]));
      case "xybox" -> XYPointField.newBoxQuery("xy", f(a[1]), f(a[2]), f(a[3]), f(a[4]));
      case "xydvbox" -> XYDocValuesField.newSlowBoxQuery("xy", f(a[1]), f(a[2]), f(a[3]), f(a[4]));
      case "xydist" -> XYPointField.newDistanceQuery("xy", f(a[1]), f(a[2]), f(a[3]));
      case "xydvdist" -> XYDocValuesField.newSlowDistanceQuery("xy", f(a[1]), f(a[2]), f(a[3]));
      case "sgeom" -> LatLonShape.newGeometryQuery("shape", rel, VerifyGeoPoints.latLon(a[2]));
      case "sdvgeom" ->
          ShapeAccess.latLonDocValuesQuery("shape", rel, VerifyGeoPoints.latLon(a[2]));
      case "sbox" -> LatLonShape.newBoxQuery("shape", rel, d(a[2]), d(a[3]), d(a[4]), d(a[5]));
      case "sdvbox" ->
          LatLonShape.newSlowDocValuesBoxQuery("shape", rel, d(a[2]), d(a[3]), d(a[4]), d(a[5]));
      case "sxygeom" -> XYShape.newGeometryQuery("xs", rel, VerifyGeoPoints.xy(a[2]));
      case "sxydvgeom" -> ShapeAccess.xyDocValuesQuery("xs", rel, VerifyGeoPoints.xy(a[2]));
      case "sxybox" -> XYShape.newBoxQuery("xs", rel, f(a[2]), f(a[3]), f(a[4]), f(a[5]));
      case "sxydvbox" ->
          XYShape.newSlowDocValuesBoxQuery("xs", rel, f(a[2]), f(a[3]), f(a[4]), f(a[5]));
      case "g3dist" -> Geo3DPoint.newDistanceQuery("g3", WGS84, d(a[1]), d(a[2]), d(a[3]));
      case "g3box" -> Geo3DPoint.newBoxQuery("g3", WGS84, d(a[1]), d(a[2]), d(a[3]), d(a[4]));
      case "g3poly" -> Geo3DPoint.newPolygonQuery("g3", WGS84, VerifyGeoPoints.polygons(a[1]));
      case "g3lpoly" -> Geo3DPoint.newLargePolygonQuery("g3", WGS84, VerifyGeoPoints.polygons(a[1]));
      case "g3path" -> Geo3DPoint.newPathQuery("g3", list(a[1]), list(a[2]), d(a[3]), WGS84);
      default -> throw new IllegalArgumentException(spec);
    };
  }

  /** The key after {@code geo:}. */
  static SortField sort(String spec) {
    String[] a = spec.split("~");
    return switch (a[0]) {
      case "dist" -> LatLonDocValuesField.newDistanceSort("ll", d(a[1]), d(a[2]));
      case "xydist" -> XYDocValuesField.newDistanceSort("xy", f(a[1]), f(a[2]));
      case "g3dist" -> Geo3DDocValuesField.newDistanceSort("g3", d(a[1]), d(a[2]), d(a[3]), WGS84);
      case "g3path" ->
          Geo3DDocValuesField.newPathSort("g3", list(a[1]), list(a[2]), d(a[3]), WGS84);
      case "g3odist" ->
          Geo3DDocValuesField.newOutsideDistanceSort("g3", d(a[1]), d(a[2]), d(a[3]), WGS84);
      case "g3obox" ->
          Geo3DDocValuesField.newOutsideBoxSort("g3", d(a[1]), d(a[2]), d(a[3]), d(a[4]), WGS84);
      default -> throw new IllegalArgumentException(spec);
    };
  }

  /** {@code nearest lat lon n}: {@code LatLonPoint.nearest}, which takes no query. */
  static String nearest(IndexSearcher s, String[] m) throws java.io.IOException {
    return VerifyGeoPoints.fieldDocs(
            "N", LatLonPoint.nearest(s, "ll", d(m[1]), d(m[2]), Integer.parseInt(m[3])))
        .replace('\t', ' ');
  }
}
