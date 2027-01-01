import org.apache.lucene.index.*;
import org.apache.lucene.store.*;
import org.apache.lucene.codecs.*;
import org.apache.lucene.util.BytesRef;
import java.io.*;
import java.util.*;
import java.nio.file.*;
class Pad extends StoredFieldVisitor {
 StoredFieldsWriter w;
 byte[] out;
 Pad(StoredFieldsWriter writer,int n){w=writer;out=new byte[n];Arrays.fill(out,(byte)'p');out[n-2]=34;out[n-1]=125;}
 public Status needsField(FieldInfo f){return Status.YES;}
 public void binaryField(FieldInfo f,byte[] b)throws IOException{
  if(f.name.equals("_source")){
   if(b[b.length-1]!=125)throw new IOException("source");
   System.arraycopy(b,0,out,0,b.length-1);
   System.arraycopy(",\"pad\":\"".getBytes(),0,out,b.length-1,8);
   Arrays.fill(out,b.length+7,Math.min(b.length+60,out.length-2),(byte)'p');
   w.writeField(f,new BytesRef(out));
  }else w.writeField(f,new BytesRef(b));
 }
 public void stringField(FieldInfo f,String s)throws IOException{w.writeField(f,s);}
 public void intField(FieldInfo f,int x)throws IOException{w.writeField(f,x);}
 public void longField(FieldInfo f,long x)throws IOException{w.writeField(f,x);}
 public void floatField(FieldInfo f,float x)throws IOException{w.writeField(f,x);}
 public void doubleField(FieldInfo f,double x)throws IOException{w.writeField(f,x);}
 public static void main(String[] a)throws Exception{
 try(var dir=FSDirectory.open(Path.of(a[0]));var r=DirectoryReader.open(dir)){
  var leaf=(SegmentReader)r.leaves().getFirst().reader();
  var si=leaf.getSegmentInfo().info;
  System.out.println(si+" "+si.getCodec());
  if(leaf.numDocs()!=5000000)throw new Error();
  for(String k:Arrays.copyOfRange(a,1,a.length)){
   var path=Path.of("batch",k);
   try(var d=FSDirectory.open(path);var w=si.getCodec().storedFieldsFormat().fieldsWriter(d,si,IOContext.DEFAULT)){
    var v=new Pad(w,Integer.parseInt(k)*1024);
    var fields=leaf.storedFields();
    for(int i=0;i<leaf.maxDoc();i++){w.startDocument();fields.document(i,v);w.finishDocument();if(i%500000==0)System.out.println(k+" "+i);}
    w.finish(leaf.maxDoc());
   }
   Files.createFile(path.resolve("done"));
  }
 }
 }
}
