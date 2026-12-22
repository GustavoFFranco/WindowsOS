using System;
using System.IO;
using System.Linq;
using System.Drawing;
using System.Diagnostics;
using System.Windows.Forms;
using System.Collections.Generic;
using System.Threading.Tasks;
using Map=System.Collections.Generic.Dictionary<string,object>;

partial class Studio {
    const string Reading="*.pdf;*.epub;*.mobi;*.azw3;*.djvu;*.cbz;*.cbr";
    const string Writing="*.txt;*.md;*.rtf;*.doc;*.docx;*.xls;*.xlsx;*.csv;*.ppt;*.pptx;*.odt;*.ods;*.odp;*.png;*.jpg;*.jpeg;*.webp";
    static bool Matches(string path,string mask){
        return mask.Split(';').Contains("*"+Path.GetExtension(path).ToLowerInvariant());
    }
    static bool AllowedFile(string path){return Matches(path,Reading)||Matches(path,Writing);}
    bool watching, narrow;
    Rectangle normal;
    readonly Dictionary<string,Form> launchers=new Dictionary<string,Form>();
    void Wide(){
        if(!narrow)return;
        narrow=false;MinimumSize=new Size(710,510);Bounds=normal;
        Post(new{op="catalog",action="wide"});
    }
    void Access(string key,Map m){
        Form old;
        if(launchers.TryGetValue(key,out old)){old.Close();launchers.Remove(key);}
        if(!(bool)m["on"])return;
        var area=Screen.PrimaryScreen.WorkingArea;
        var pt=new Point(Num(m,"x",area.Right-66),Num(m,"y",area.Top+160+(key=="library"?0:60)));
        area=Screen.FromPoint(pt).WorkingArea;
        var button=new Form{FormBorderStyle=FormBorderStyle.None,ShowInTaskbar=false,StartPosition=FormStartPosition.Manual,
            Size=new Size(46,46),Location=new Point(Math.Max(area.Left,Math.Min(area.Right-46,pt.X)),Math.Max(area.Top,Math.Min(area.Bottom-46,pt.Y)))};
        button.TopMost=m.ContainsKey("above")&&(bool)m["above"];
        Round(button,15);
        var label=key=="library"?"Biblioteca":"Rascunhos";
        var face=new Button{Dock=DockStyle.Fill,Text=key=="library"?"\uE736":"\uE70B",AccessibleName=label,Font=new Font("Segoe MDL2 Assets",15),
            ForeColor=Color.White,BackColor=key=="library"?Color.FromArgb(88,69,161):Color.FromArgb(39,91,119),FlatStyle=FlatStyle.Flat,Cursor=Cursors.Hand};
        face.FlatAppearance.BorderSize=0;
        var tip=new ToolTip();tip.SetToolTip(face,label+" · Arraste para mover");
        button.FormClosed+=(s,e)=>tip.Dispose();
        button.Controls.Add(face);
        Point start=Point.Empty,origin=Point.Empty;
        bool moved=false;
        face.MouseDown+=(s,e)=>{start=Cursor.Position;origin=button.Location;moved=false;};
        face.MouseMove+=(s,e)=>{
            if(e.Button!=MouseButtons.Left)return;
            int dx=Cursor.Position.X-start.X,dy=Cursor.Position.Y-start.Y;
            if(!moved&&Math.Abs(dx)+Math.Abs(dy)<6)return;
            moved=true;
            var screen=Screen.FromPoint(Cursor.Position).WorkingArea;
            button.Location=new Point(Math.Max(screen.Left,Math.Min(screen.Right-46,origin.X+dx)),Math.Max(screen.Top,Math.Min(screen.Bottom-46,origin.Y+dy)));
        };
        face.MouseUp+=(s,e)=>{if(moved)Post(new{op="catalog",action="position",key,x=button.Left,y=button.Top});};
        face.Click+=(s,e)=>{
            if(moved)return;
            if(!narrow){
                if(WindowState!=FormWindowState.Normal)WindowState=FormWindowState.Normal;
                normal=Bounds;narrow=true;MinimumSize=new Size(365,400);
            }
            var screen=Screen.FromControl(button).WorkingArea;
            int width=Math.Min(540,screen.Width-60);
            Bounds=new Rectangle(button.Left<screen.Left+screen.Width/2?screen.Left+56:screen.Right-width-56,screen.Top+12,width,screen.Height-24);
            Show();Activate();Post(new{op="catalog",action="sidebar",key});
        };
        launchers[key]=button;
        if(!test&&ShouldShow(button))button.Show();
    }
    async void Catalog(Map m){
        var key=Str(m,"key");var action=Str(m,"action");
        try{
            switch(action){
            case "watch":watching=(bool)m["on"];break;
            case "access":if(key=="library"||key=="drafts")Access(key,m);break;
            case "wide":Wide();break;
            case "notepad":Process.Start(Path.Combine(Environment.SystemDirectory,"notepad.exe"));break;
            case "folder":
                using(var dlg=new FolderBrowserDialog{Description="Acompanhar livros nesta pasta",ShowNewFolderButton=false}){
                    if(dlg.ShowDialog(this)==DialogResult.OK)Post(new{op="catalog",action,path=dlg.SelectedPath,shelf=Str(m,"shelf")});
                }break;
            case "pick":
                var mask=key=="library"?Reading:Writing;
                using(var dlg=new OpenFileDialog{Filter=(key=="library"?"Livros e apostilas":"Documentos e imagens")+"|"+mask,Multiselect=Str(m,"replace")==""}){
                    if(dlg.ShowDialog(this)==DialogResult.OK)Post(new{op="catalog",action,key,paths=dlg.FileNames.Where(p=>Matches(p,mask)).ToArray(),replace=Str(m,"replace"),shelf=Str(m,"shelf")});
                }break;
            case "scan":
                var folders=((System.Collections.IEnumerable)m["folders"]).OfType<string>().ToArray();
                var known=((System.Collections.IEnumerable)m["known"]).OfType<string>().ToArray();
                var result=await Task.Run(()=>ScanFiles(folders,known));
                if(!IsDisposed)Post(result);
                break;
            }
        }catch(Exception ex){if(!IsDisposed)Post(new{op="catalog",action="failure",text=ex.Message});}
    }
    void TestCatalog(){
        var dir=Path.Combine(root,"qa-"+Guid.NewGuid().ToString("N").Substring(0,8));
        Directory.CreateDirectory(dir);
        string old=Path.Combine(dir,"studio.json");
        File.WriteAllText(old,"legacy");
        Save(old,"catalog",true);Save(old,"edited",false);
        if(File.ReadAllText(Directory.GetFiles(dir,"studio-before-catalog-*.json").Single())!="legacy"||File.ReadAllText(old)!="edited")
            throw new Exception("Backup da migração");
        File.WriteAllText(Path.Combine(dir,"Livro.PDF"),"sample");
        File.WriteAllText(Path.Combine(dir,"minuta.docx"),"sample");
        var result=json.Serialize(ScanFiles(new[]{dir},new[]{Path.Combine(dir,"missing.pdf")}));
        if(!result.Contains("Livro.PDF")||result.Contains("minuta.docx")||!result.Contains("missing.pdf"))throw new Exception("Falha na pasta");
        var repeat=json.Serialize(ScanFiles(new[]{dir},new[]{Path.Combine(dir,"livro.pdf")}));
        if(repeat.Contains("Livro.PDF"))throw new Exception("Livro repetido");
        Access("library",new Map{{"on",true}});
        Access("drafts",new Map{{"on",true}});
        if(launchers.Count!=2)throw new Exception("Atalhos");
        Access("library",new Map{{"on",false}});
        Access("drafts",new Map{{"on",false}});
    }
    static object ScanFiles(string[] folders,string[] known){
        var files=new List<object>();var errors=new List<string>();
        var seen=new HashSet<string>(known,StringComparer.OrdinalIgnoreCase);
        foreach(var folder in folders){
            try{
                foreach(string path in Directory.EnumerateFiles(folder)){
                    if(!Matches(path,Reading)||!seen.Add(path))continue;
                    if(files.Count>=4000){errors.Add(folder);break;}
                    files.Add(new{folder,path});
                }
            }catch(Exception){errors.Add(folder);}
        }
        return new{op="catalog",action="scan",files,errors,missing=known.Where(p=>!File.Exists(p)).ToArray()};
    }
}
